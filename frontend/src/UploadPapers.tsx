import { useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { FileText, LoaderCircle, Upload, X } from 'lucide-react'
import { request } from './api'
import type { PaperReport } from './api'

const maxPaperBytes = 12 * 1024 * 1024

interface PendingPaper {
  id: number
  file: File
  year: string
  phase: string
  status: 'pending' | 'analyzing' | 'done' | 'error'
  error?: string
}

interface AnalysisRun {
  total: number
  finished: number
  saved: number
}

function validYear(year: string) {
  const number = Number(year)
  return Number.isInteger(number) && number >= 1900 && number <= 2200
}

export function UploadPapers({ path, phases, onAnalyzed, onBusyChange, locked = false }: {
  path: string
  phases: string[]
  onAnalyzed: (report: PaperReport) => void
  onBusyChange?: (busy: boolean) => void
  locked?: boolean
}) {
  const [queue, setQueue] = useState<PendingPaper[]>([])
  const [year, setYear] = useState('')
  const [phase, setPhase] = useState('')
  const [errors, setErrors] = useState<string[]>([])
  const [run, setRun] = useState<AnalysisRun>()
  const sequence = useRef(0)
  const analyzing = useRef(false)
  const busy = run !== undefined && run.finished < run.total
  const unavailable = busy || locked
  const currentFile = queue.find(item => item.status === 'analyzing')?.file.name
  const pending = queue.filter(item => item.status === 'pending')
  const failed = queue.filter(item => item.status === 'error')

  function canAnalyze(items: PendingPaper[]) {
    return items.length > 0 && items.every(item => validYear(item.year || year) && (item.phase || phase))
  }

  function addFiles(input: HTMLInputElement) {
    const files = Array.from(input.files ?? [])
    input.value = ''
    if (!files.length) return
    const rejected: string[] = []
    const added: PendingPaper[] = []
    for (const file of files) {
      if (file.size > maxPaperBytes) {
        rejected.push(file.name + ' · deve ter até 12 MB.')
      } else if (!/\.(pdf|txt)$/i.test(file.name)) {
        rejected.push(file.name + ' · escolha um PDF ou TXT.')
      } else if (file.size === 0) {
        rejected.push(file.name + ' · arquivo vazio.')
      } else {
        added.push({ id: ++sequence.current, file, year: '', phase: '', status: 'pending' })
      }
    }
    setErrors(rejected)
    if (added.length) {
      setQueue(previous => [...previous.filter(item => item.status !== 'done'), ...added])
      setRun(undefined)
    }
  }

  function updatePaper(id: number, changes: Partial<PendingPaper>) {
    setQueue(previous => previous.map(item => item.id === id ? { ...item, ...changes } : item))
  }

  async function analyze(items: PendingPaper[]) {
    if (locked || analyzing.current || !canAnalyze(items)) return
    analyzing.current = true
    onBusyChange?.(true)
    let saved = 0
    setRun({ total: items.length, finished: 0, saved })
    for (const [index, item] of items.entries()) {
      updatePaper(item.id, { status: 'analyzing', error: undefined })
      const data = new FormData()
      data.set('file', item.file)
      data.set('year', String(Number(item.year || year)))
      data.set('phase', item.phase || phase)
      try {
        const report = await request<PaperReport>(path, { method: 'POST', body: data })
        onAnalyzed(report)
        saved++
        updatePaper(item.id, { status: 'done' })
      } catch (error) {
        updatePaper(item.id, {
          status: 'error', error: error instanceof Error ? error.message : 'Falha ao analisar a prova.',
        })
      }
      setRun({ total: items.length, finished: index + 1, saved })
    }
    analyzing.current = false
    onBusyChange?.(false)
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    void analyze(pending)
  }

  const errorsInRun = run ? run.finished - run.saved : 0
  const result = run
    ? (run.saved === 1 ? '1 prova analisada.' : run.saved + ' provas analisadas.') +
      (errorsInRun === 0 ? '' : errorsInRun === 1 ? ' 1 arquivo com erro.' : ' ' + errorsInRun + ' arquivos com erro.')
    : ''

  return <section className="panel project-card upload-panel" aria-labelledby="upload-title">
    <header className="project-card-heading">
      <span className="panel-mark"><Upload size={20} aria-hidden="true" /></span>
      <h2 id="upload-title">Adicionar provas</h2>
    </header>
    <form className="upload-form" noValidate onSubmit={submit}>
      <label className="upload-picker">
        <span id="paper-file-label">Arquivos das provas</span>
        <input type="file" accept=".pdf,.txt,application/pdf,text/plain" multiple disabled={unavailable}
          aria-labelledby="paper-file-label" aria-describedby="paper-file-help" onChange={event => addFiles(event.currentTarget)} />
        <span className="upload-picker-box">
          <span className="panel-mark"><FileText size={20} aria-hidden="true" /></span>
          <span className="upload-picker-copy">
            <strong className="upload-picker-action">{queue.length ? 'Adicionar mais arquivos' : 'Escolher arquivos'}</strong>
            <small id="paper-file-help">PDF com texto selecionável ou TXT, até 12 MB por arquivo</small>
          </span>
        </span>
      </label>
      {errors.length > 0 && <ul className="upload-validation" role="alert">
        {errors.map((error, index) => <li key={index}>{error}</li>)}
      </ul>}
      <fieldset className="upload-defaults" disabled={unavailable}>
        <legend>Ano e fase do lote</legend>
        <div className="upload-fields">
          <label>Ano<input type="number" min={1900} max={2200} value={year}
            placeholder="Ex. 2026" onChange={event => setYear(event.target.value)} /></label>
          <label>Fase<select value={phase} onChange={event => setPhase(event.target.value)}>
            <option value="">Escolha a fase</option>
            {phases.map(item => <option key={item}>{item}</option>)}
          </select></label>
        </div>
      </fieldset>
      {queue.length > 0 && <ul className="upload-queue" aria-label="Arquivos selecionados">
        {queue.map(item => <li key={item.id}>
          <FileText size={18} aria-hidden="true" />
          <div className="upload-queue-details">
            <strong>{item.file.name}</strong>
            <small>{item.status === 'done' ? 'Analisado' : item.status === 'error' ? 'Erro na análise' :
              item.status === 'analyzing' ? 'Em andamento' : busy ? 'Na fila' : 'Aguardando envio'}</small>
            {item.error && <p className="error upload-error" role="alert">{item.error}</p>}
            {!unavailable && item.status !== 'done' && <details>
              <summary aria-label={'Editar ano e fase de ' + item.file.name}>Editar ano e fase</summary>
              <div className="upload-fields">
                <label>Ano<input aria-label={'Ano de ' + item.file.name} type="number" min={1900} max={2200}
                  placeholder={year || 'Ex. 2026'} value={item.year}
                  onChange={event => updatePaper(item.id, { year: event.target.value })} /></label>
                <label>Fase<select aria-label={'Fase de ' + item.file.name} value={item.phase}
                  onChange={event => updatePaper(item.id, { phase: event.target.value })}>
                  <option value="">{phase || 'Usar fase do lote'}</option>
                  {phases.map(phase => <option key={phase}>{phase}</option>)}
                </select></label>
              </div>
            </details>}
          </div>
          {!unavailable && item.status !== 'done' && <button className="icon-button" type="button" aria-label={'Remover ' + item.file.name}
            onClick={() => setQueue(previous => previous.filter(entry => entry.id !== item.id))}>
            <X size={16} aria-hidden="true" />
          </button>}
        </li>)}
      </ul>}
      {run && <div className="upload-progress">
        <div className="upload-progress-status" role="status" aria-atomic="true">
          <strong>{busy && <LoaderCircle size={16} aria-hidden="true" />}{busy ? 'Enviando e analisando ' + currentFile : result}</strong>
          <span>{run.finished} de {run.total} concluídos</span>
        </div>
        <progress aria-label="Progresso da análise" max={run.total} value={run.finished} />
      </div>}
      <div className="upload-submit">
        {failed.length > 0 && !busy && <button type="button" className="button" disabled={unavailable || !canAnalyze(failed)}
          onClick={() => void analyze(failed)}>Tentar novamente</button>}
        <button type="submit" className="button primary" disabled={unavailable || !canAnalyze(pending)}>
          <Upload size={16} aria-hidden="true" />{busy ? 'Analisando…' : 'Enviar e analisar'}
        </button>
      </div>
    </form>
  </section>
}

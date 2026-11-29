import { useState } from 'react'
import type { FormEvent } from 'react'
import { Empty, External, Modal } from './Dialogs'
import { request, sendJson } from './api'
import type { Exam, OfficialCandidate, OfficialSearch, PaperReport, Project, RecentPull } from './api'
import { paperPhases } from './ProjectWorkspace'

const perPage = 8

export function OfficialSources({ project, exams, onBank, onSaved, onClose }: {
  project: Project
  exams: Exam[]
  onBank: (exam: Exam) => Promise<void>
  onSaved: () => void
  onClose: () => void
}) {
  const [bank, setBank] = useState(project.exam_slug ?? '')
  const [query, setQuery] = useState('')
  const [result, setResult] = useState<OfficialSearch>()
  const [page, setPage] = useState(1)
  const [searching, setSearching] = useState(false)
  const [saving, setSaving] = useState(false)
  const [saved, setSaved] = useState<Set<string>>(new Set())
  const [candidate, setCandidate] = useState<OfficialCandidate>()
  const [metadata, setMetadata] = useState({ year: '', phase: '' })
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const [failures, setFailures] = useState<string[]>([])
  const endpoint = '/projects/' + project.id
  const pageCount = Math.ceil((result?.results.length ?? 0) / perPage)
  const visible = result?.results.slice((page - 1) * perPage, page * perPage) ?? []

  async function search(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const exam = exams.find(exam => exam.slug === bank)
    if (!exam || searching || saving) return
    setSearching(true)
    setError('')
    setStatus('')
    setCandidate(undefined)
    try {
      await onBank(exam)
      const params = new URLSearchParams({ q: query.trim() })
      setResult(await request<OfficialSearch>(endpoint + '/sources?' + params))
      setPage(1)
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : 'Falha ao consultar a banca.')
    } finally {
      setSearching(false)
    }
  }

  async function pull(item: OfficialCandidate, year: number, phase: string) {
    setSaving(true)
    setError('')
    setStatus('')
    try {
      await sendJson<PaperReport>(endpoint + '/official', 'POST', { exam_slug: bank, url: item.url, year, phase })
      setSaved(previous => new Set([...previous, item.url]))
      setCandidate(undefined)
      setStatus('Caderno guardado. Consulte a análise em Provas oficiais.')
      onSaved()
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : 'Falha ao guardar o caderno.')
    } finally {
      setSaving(false)
    }
  }

  async function pullRecent() {
    const exam = exams.find(exam => exam.slug === bank)
    if (!exam || searching || saving) return
    setSaving(true)
    setError('')
    setStatus('')
    setFailures([])
    try {
      await onBank(exam)
      const batch = await sendJson<RecentPull>(endpoint + '/official/recent', 'POST', { exam_slug: bank })
      setStatus(`${batch.added} cadernos guardados · ${batch.duplicated} já estavam no projeto`)
      setFailures(batch.failed)
      onSaved()
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : 'Falha ao puxar os cadernos recentes.')
    } finally {
      setSaving(false)
    }
  }

  function select(item: OfficialCandidate) {
    if (item.year && item.phase) {
      void pull(item, item.year, item.phase)
      return
    }
    setCandidate(item)
    setMetadata({ year: String(item.year ?? ''), phase: item.phase ?? '' })
  }

  return <Modal title="Buscar provas oficiais" onClose={onClose}>
    <form className="source-form" onSubmit={search}>
      <label>Banca<select value={bank} required disabled={searching || saving} onChange={event => {
        setBank(event.target.value); setResult(undefined); setCandidate(undefined)
      }}>
        <option value="">Escolha a banca</option>
        {exams.map(exam => <option key={exam.slug} value={exam.slug}>{exam.board} · {exam.name}</option>)}
      </select></label>
      <label>Tema, ano ou fase<input value={query} maxLength={100}
        onChange={event => setQuery(event.target.value)} placeholder="Ex. geometria plana 2026" /></label>
      <button className="button" disabled={!bank || searching || saving}>
        {searching ? 'Consultando a banca…' : 'Buscar na internet'}
      </button>
      <button type="button" className="button primary" disabled={!bank || searching || saving}
        onClick={() => void pullRecent()}>
        {saving ? 'Guardando…' : 'Puxar mais recentes'}
      </button>
    </form>
    {error && <p className="error source-status" role="alert">{error}</p>}
    {status && <p className="source-status" role="status">{status}</p>}
    {failures.length > 0 && <details className="source-status">
      <summary>{failures.length} cadernos ficaram pendentes</summary>
      <ul>{failures.map((failure, index) => <li key={index}>{failure}</li>)}</ul>
    </details>}
    {result && <>
      <p className="source-status">{result.online ? 'Consulta ao acervo oficial concluída.'
        : 'O site da banca está indisponível. Veja os links oficiais já catalogados.'}</p>
      {visible.length ? <div className="project-list">{visible.map(item =>
        <article className="source-result" key={item.url}>
          <div><strong>{item.title}</strong>
            <small>{[item.year, item.phase, item.catalogued ? 'No catálogo' : 'Encontrado na banca',
              item.matching_questions > 0 && item.matching_questions + (item.matching_questions === 1 ? ' questão encontrada' : ' questões encontradas')].filter(Boolean).join(' · ')}</small>
          </div>
          <div className="actions">
            <External url={item.url}>Abrir na banca</External>
            <button className="button" type="button" disabled={saving || searching || saved.has(item.url)}
              onClick={() => select(item)}>{saved.has(item.url) ? 'Guardado' : 'Guardar e analisar'}</button>
          </div>
          {candidate?.url === item.url && <form className="source-form source-metadata" onSubmit={event => {
            event.preventDefault()
            void pull(item, Number(metadata.year), metadata.phase)
          }}>
            <label>Ano<input type="number" min={1900} max={2200} value={metadata.year} required
              readOnly={item.year !== null} onChange={event => setMetadata({ ...metadata, year: event.target.value })} /></label>
            <label>Fase<select value={metadata.phase} required disabled={item.phase !== null}
              onChange={event => setMetadata({ ...metadata, phase: event.target.value })}>
              <option value="">Escolha a fase</option>
              {paperPhases.map(phase => <option key={phase}>{phase}</option>)}
            </select></label>
            <button className="button primary" disabled={saving || !metadata.year || !metadata.phase}>Confirmar e guardar</button>
          </form>}
        </article>,
      )}</div> : <Empty>Não foram encontrados cadernos para essa busca.</Empty>}
      {pageCount > 1 && <div className="table-pagination source-status" role="group" aria-label="Páginas das fontes">
        <button className="button" disabled={page <= 1 || saving} onClick={() => { setPage(page - 1); setCandidate(undefined) }}>Anterior</button>
        <span>Página {page} de {pageCount}</span>
        <button className="button" disabled={page >= pageCount || saving} onClick={() => { setPage(page + 1); setCandidate(undefined) }}>Próxima</button>
      </div>}
    </>}
  </Modal>
}

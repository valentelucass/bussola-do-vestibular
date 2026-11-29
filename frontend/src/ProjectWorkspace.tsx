import { useState } from 'react'
import type { FormEvent } from 'react'
import { ChevronRight, ClipboardList, CloudDownload, FileText, FolderOpen, FolderPlus, Upload } from 'lucide-react'
import { Empty, External, Loading } from './Dialogs'
import { request, sendJson, useRequest } from './api'
import type { PaperReport, Project } from './api'

export function Projects({ onOpen }: { onOpen: (project: Project) => void }) {
  const projects = useRequest<Project[]>('/projects')
  const [name, setName] = useState('')
  const [error, setError] = useState('')
  const [creating, setCreating] = useState(false)

  async function create(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!name.trim() || creating) return
    setCreating(true)
    setError('')
    try {
      onOpen(await sendJson<Project>('/projects', 'POST', { name: name.trim() }))
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : 'Falha ao criar o projeto.')
    } finally {
      setCreating(false)
    }
  }

  return <div className="project-overview">
    <section className="panel project-card" aria-labelledby="new-project-title">
      <header className="project-card-heading">
        <span className="panel-mark"><FolderPlus size={20} aria-hidden="true" /></span>
        <h2 id="new-project-title">Novo projeto</h2>
      </header>
      <p>Crie um projeto para organizar seus vestibulares e provas.</p>
      <form className="project-form" onSubmit={create}>
        <label>Nome do projeto<input value={name} maxLength={100} required
          onChange={event => setName(event.target.value)} placeholder="Ex. Vestibulares 2027" /></label>
        {error && <p className="error" role="alert">{error}</p>}
        <button type="submit" className="button primary" disabled={!name.trim() || creating}>
          {creating ? 'Criando…' : 'Criar projeto'}
        </button>
      </form>
    </section>
    <section className="panel project-card" aria-labelledby="my-projects-title">
      <header className="project-card-heading">
        <span className="panel-mark"><FolderOpen size={20} aria-hidden="true" /></span>
        <h2 id="my-projects-title">Meus projetos</h2>
      </header>
      {projects.data?.length ? <ul className="project-list" aria-label="Projetos salvos">{projects.data.map(project =>
        <li key={project.id}>
          <button type="button" className="button project-link" onClick={() => onOpen(project)}>
            <FolderOpen size={18} aria-hidden="true" /><span>{project.name}</span>
            <ChevronRight size={16} aria-hidden="true" />
          </button>
        </li>,
      )}</ul> : <div className="project-status">
        {projects.error ? <Empty>
          <p>Não foi possível carregar seus projetos.</p>
          <button type="button" className="button" onClick={projects.retry}>Tentar novamente</button>
        </Empty> : <Empty><p>{projects.data ? 'Você ainda não tem projetos.' : 'Carregando projetos…'}</p></Empty>}
      </div>}
    </section>
  </div>
}

export function ProjectHome({ name, onOfficial, onUpload }: {
  name: string; onOfficial: () => void; onUpload: () => void
}) {
  return <section className="project-start">
    <button className="panel project-card project-choice" onClick={onOfficial}>
      <CloudDownload className="project-icon" size={24} aria-hidden="true" />
      <h2>Acervo oficial</h2>
      <p>Escolha uma banca e consulte o histórico e os cadernos oficiais.</p>
    </button>
    <button className="panel project-card project-choice" onClick={onUpload}>
      <Upload className="project-icon" size={24} aria-hidden="true" />
      <h2>Provas enviadas</h2>
      <p>Adicione seus próprios arquivos e analise o conteúdo que apareceu neles.</p>
    </button>
    <p className="project-note">Cada origem tem sua própria análise dentro de {name}.</p>
  </section>
}

export const paperPhases = ['Objetiva', 'Discursiva', 'Fase única']
const frequency = new Intl.NumberFormat('pt-BR', { style: 'percent', maximumFractionDigits: 1 })

export function ProjectPapers({ projectId, origin }: {
  projectId: number; origin: 'uploads' | 'official'
}) {
  const path = '/projects/' + projectId + '/' + origin
  const response = useRequest<PaperReport>(path)
  const [updated, setUpdated] = useState<PaperReport>()
  const [file, setFile] = useState<File>()
  const [year, setYear] = useState('')
  const [phase, setPhase] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const report = updated ?? response.data
  const own = origin === 'uploads'

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!file || busy) return
    setError('')
    if (file.size > 12 * 1024 * 1024) {
      setError('Selecione um arquivo de até 12 MB.')
      return
    }
    const form = new FormData(event.currentTarget)
    setBusy(true)
    try {
      setUpdated(await request<PaperReport>(path, { method: 'POST', body: form }))
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : 'Falha ao analisar a prova.')
    } finally {
      setBusy(false)
    }
  }

  return <section className="project-paper-section">
    {own && <div className="panel project-card upload-panel">
      <h2>Adicionar uma prova</h2>
      <p>Envie um PDF com texto selecionável ou um TXT de até 12 MB.</p>
      <form className="upload-form" onSubmit={submit}>
        <label>Arquivo<input type="file" name="file" accept=".pdf,.txt,application/pdf,text/plain"
          required onChange={event => setFile(event.currentTarget.files?.[0])} /></label>
        <label>Ano<input type="number" name="year" min={1900} max={2200} required value={year}
          onChange={event => setYear(event.target.value)} /></label>
        <label>Fase<select name="phase" required value={phase} onChange={event => setPhase(event.target.value)}>
          <option value="">Escolha a fase</option>
          {paperPhases.map(item => <option key={item}>{item}</option>)}
        </select></label>
        <button className="button primary" disabled={!file || !year || !phase || busy}>
          {busy ? 'Analisando…' : 'Enviar e analisar'}
        </button>
      </form>
      {error && <p className="error" role="alert">{error}</p>}
    </div>}
    {report ? report.papers.length ? <>
      <div className="panel project-card">
        <h2>{own ? 'Análise das provas enviadas' : 'Análise dos cadernos baixados'}</h2>
        <p>{report.papers.length} {report.papers.length === 1 ? 'caderno' : 'cadernos'} · {report.total} questões identificadas · {report.classified} classificadas</p>
        {report.classified < report.total && <p>{report.total - report.classified} questões ficaram sem classificação segura.</p>}
        {report.topics.length > 0 && <ol className="project-topics">{report.topics.map(item =>
          <li key={item.subject + ':' + item.topic}>
            <span><strong>{item.topic}</strong><small>{item.subject}</small></span>
            <span>{frequency.format(item.count / item.subject_total)} <small>{item.count} de {item.subject_total}</small></span>
          </li>,
        )}</ol>}
      </div>
      <div className="panel project-card">
        <h2>{own ? 'Arquivos enviados' : 'Cadernos guardados no projeto'}</h2>
        <div className="project-list">{report.papers.map(paper =>
          <article key={paper.id} className="project-paper">
            <FileText className="project-icon" size={22} aria-hidden="true" />
            <div>
              <h3>{paper.title}</h3>
              <p>{paper.year} · {paper.phase} · {paper.questions.length} questões</p>
              <div className="actions">
                <a className="button" href={'/api/projects/' + projectId + '/papers/' + paper.id + '/file'}>Baixar original</a>
                {paper.source_url && <External url={paper.source_url}>Abrir na banca</External>}
              </div>
              {paper.questions.length ? <details>
                <summary>Ver questões identificadas</summary>
                {paper.questions.map(question => <div key={question.label} className="project-question">
                  <strong>Questão {question.label} · página {question.page}</strong>
                  {question.topic && <small>{question.subject} · {question.topic}</small>}
                  <p className="statement">{question.statement}</p>
                </div>)}
              </details> : <p>O arquivo está salvo. Nenhuma questão numerada foi identificada no texto.</p>}
            </div>
          </article>,
        )}</div>
      </div>
    </> : own ? <Empty><ClipboardList size={24} aria-hidden="true" /><p>As provas enviadas aparecem aqui.</p></Empty> : null
      : <Loading error={response.error} retry={response.retry} />}
  </section>
}

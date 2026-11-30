import { useEffect, useId, useState } from 'react'
import type { FormEvent } from 'react'
import { ArrowRight, Check, ChevronRight, ClipboardList, FileText, FolderOpen, FolderPlus, Upload } from 'lucide-react'
import { Empty, External, Loading } from './Dialogs'
import { request, sendJson, useRequest } from './api'
import type { PaperReport, Project } from './api'
import { UploadPapers } from './UploadPapers'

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

export function ProjectHome({ onOfficial, onUpload }: {
  onOfficial: () => void; onUpload: () => void
}) {
  return <section className="project-home project-view" aria-labelledby="project-home-title">
    <header className="project-home-heading">
      <h2 id="project-home-title">Como você quer estudar?</h2>
      <p>Consulte o histórico de uma banca ou monte uma análise com suas próprias provas.</p>
    </header>
    <div className="project-choices">
      <button type="button" className="panel project-choice" onClick={onOfficial}
        aria-labelledby="project-official-title" aria-describedby="project-official-description">
        <span className="project-scene project-scene-book" aria-hidden="true">
          <span className="scene-book">
            <span className="scene-page scene-page-left" />
            <span className="scene-page scene-page-right" />
          </span>
          <span className="scene-seal"><Check size={16} strokeWidth={2.5} /></span>
        </span>
        <span className="project-choice-copy">
          <strong id="project-official-title">Acervo oficial</strong>
          <span id="project-official-description">Explore os cadernos e descubra o que mais cai em cada banca.</span>
          <span className="project-choice-action">Explorar acervo <ArrowRight size={17} aria-hidden="true" /></span>
        </span>
      </button>
      <button type="button" className="panel project-choice" onClick={onUpload}
        aria-labelledby="project-uploads-title" aria-describedby="project-uploads-description">
        <span className="project-scene project-scene-upload" aria-hidden="true">
          <span className="scene-tray-back" />
          <span className="scene-sheet"><FileText size={31} strokeWidth={1.5} /></span>
          <span className="scene-tray-front"><Upload size={18} strokeWidth={2} /></span>
        </span>
        <span className="project-choice-copy">
          <strong id="project-uploads-title">Provas enviadas</strong>
          <span id="project-uploads-description">Adicione seus arquivos e veja quais conteúdos aparecem neles.</span>
          <span className="project-choice-action">Gerenciar provas <ArrowRight size={17} aria-hidden="true" /></span>
        </span>
      </button>
    </div>
  </section>
}

export const paperPhases = ['Objetiva', 'Discursiva', 'Fase única']
const frequency = new Intl.NumberFormat('pt-BR', { style: 'percent', maximumFractionDigits: 1 })

export function ProjectPapers({ projectId, origin, visible = true, onReport, onFrequency, onPlan }: {
  projectId: number; origin: 'uploads' | 'official'; visible?: boolean
  onReport?: (report: PaperReport) => void; onFrequency?: () => void; onPlan?: () => void
}) {
  const path = '/projects/' + projectId + '/' + origin
  const response = useRequest<PaperReport>(visible || onReport ? path : null)
  const [updated, setUpdated] = useState<PaperReport>()
  const [uploading, setUploading] = useState(false)
  const [reanalyzing, setReanalyzing] = useState<number>()
  const [feedback, setFeedback] = useState<{ id: number; message: string; error: boolean }>()
  const report = updated ?? response.data
  const own = origin === 'uploads'
  useEffect(() => {
    if (report) onReport?.(report)
  }, [onReport, report])
  const reportId = useId()

  async function reanalyze(id: number) {
    if (uploading || reanalyzing !== undefined) return
    setReanalyzing(id)
    setFeedback(undefined)
    try {
      setUpdated(await request<PaperReport>(path + '/' + id + '/analysis', { method: 'POST' }))
      setFeedback({ id, message: 'Análise atualizada.', error: false })
    } catch (failure) {
      setFeedback({ id, message: failure instanceof Error ? failure.message : 'A reanálise falhou.', error: true })
    } finally {
      setReanalyzing(undefined)
    }
  }

  return <section hidden={!visible} className={own ? 'project-paper-section project-view project-uploads' : 'project-paper-section'}>
    {own && <UploadPapers path={path} phases={paperPhases} onAnalyzed={setUpdated}
      onBusyChange={setUploading} locked={reanalyzing !== undefined} />}
    {visible && (report ? report.papers.length ? <section className="project-paper-results" aria-label={own ? 'Resultados das provas enviadas' : 'Resultados dos cadernos baixados'}>
      <section className="panel project-card" aria-labelledby={reportId + '-analysis'}>
        <h2 id={reportId + '-analysis'}>{own ? 'Análise das provas enviadas' : 'Análise dos cadernos baixados'}</h2>
        <p>{report.papers.length} {report.papers.length === 1 ? 'caderno' : 'cadernos'} · {report.total} {report.total === 1 ? 'questão identificada' : 'questões identificadas'} · {report.classified} {report.classified === 1 ? 'classificada' : 'classificadas'}</p>
        {report.classified < report.total && <p>{report.total - report.classified === 1 ? '1 questão ficou' :
          (report.total - report.classified) + ' questões ficaram'} sem classificação segura.</p>}
        {report.topics.length > 0 && <ol className="project-topics">{report.topics.map(item =>
          <li key={item.subject + ':' + item.topic}>
            <span><strong>{item.topic}</strong><small>{item.subject}</small></span>
            <span>{frequency.format(item.count / item.subject_total)} <small>{item.count} de {item.subject_total}</small></span>
          </li>,
        )}</ol>}
        {own && report.total > 0 && <div className="actions upload-study-actions">
          {onFrequency && <button type="button" className="button primary" onClick={onFrequency}>Ver frequência</button>}
          {onPlan && <button type="button" className="button" onClick={onPlan}>Abrir plano de estudo</button>}
        </div>}
      </section>
      <section className="panel project-card" aria-labelledby={reportId + '-files'}>
        <h2 id={reportId + '-files'}>{own ? 'Arquivos enviados' : 'Cadernos guardados no projeto'}</h2>
        <div className="project-list">{report.papers.map(paper =>
          <article key={paper.id} className="project-paper">
            <FileText className="project-icon" size={22} aria-hidden="true" />
            <div>
              <h3>{paper.title}</h3>
              <p>{paper.year} · {paper.phase} · {paper.questions.length} {paper.questions.length === 1 ? 'questão' : 'questões'}</p>
              <div className="actions">
                <a className="button" href={'/api/projects/' + projectId + '/papers/' + paper.id + '/file'}>Baixar original</a>
                {own && <button type="button" className="button" disabled={uploading || reanalyzing !== undefined}
                  aria-label={(reanalyzing === paper.id ? 'Reanalisando ' : 'Reanalisar ') + paper.title}
                  onClick={() => void reanalyze(paper.id)}>{reanalyzing === paper.id ? 'Reanalisando…' : 'Reanalisar'}</button>}
                {paper.source_url && <External url={paper.source_url}>Abrir na banca</External>}
              </div>
              {reanalyzing === paper.id && <p role="status">Analisando o arquivo salvo…</p>}
              {feedback?.id === paper.id && <p className={feedback.error ? 'error' : undefined}
                role={feedback.error ? 'alert' : 'status'}>{feedback.message}</p>}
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
      </section>
    </section> : own ? <Empty>
      <ClipboardList size={24} aria-hidden="true" />
      <h2>Nenhuma prova enviada</h2>
      <p>As provas enviadas aparecem aqui.</p>
    </Empty> : null
      : own ? <Empty>{response.error ? <>
        <p>Não foi possível carregar as provas enviadas.</p>
        <button type="button" className="button" onClick={response.retry}>Tentar novamente</button>
      </> : <p>Carregando provas enviadas…</p>}</Empty>
        : <Loading error={response.error} retry={response.retry} />)}
  </section>
}

import { useId, useRef, useState, useSyncExternalStore } from 'react'
import type { RefObject } from 'react'
import { BookOpen, CalendarDays, ChevronRight, ClipboardList, FileQuestion, FileText } from 'lucide-react'
import { Empty, External } from './Dialogs'
import { Tooltip } from './Tooltip'
import type { Paper, Priority, Study, Topic, Trend } from './api'

const labels: Record<Trend, string> = {
  todos: 'Todos os anos', recente: 'Só nos mais recentes', sumiu: 'Ausente no último ano',
  intermitente: 'Intermitente', insuficiente: 'Apenas um ano',
}
const priorities: { id: Priority; title: string; detail: string }[] = [
  { id: 'primeiro', title: 'Estude primeiro', detail: 'Os três mais frequentes de cada matéria.' },
  { id: 'reforco', title: 'Reforce em seguida', detail: 'Do quarto ao sexto conteúdo de cada matéria.' },
  { id: 'depois', title: 'Deixe para depois', detail: 'Os temas para revisar depois das primeiras etapas.' },
]
const percent = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 1 })
const topicsPerPage = 15
const planTopicsPerPage = 6
const tallPlanViewport = '(min-width: 1100px) and (min-height: 820px)'

function getPlanPageSize() {
  return window.matchMedia?.(tallPlanViewport).matches ? 10 : planTopicsPerPage
}

function subscribeToPlanPageSize(onChange: () => void) {
  const viewport = window.matchMedia?.(tallPlanViewport)
  viewport?.addEventListener('change', onChange)
  return () => viewport?.removeEventListener('change', onChange)
}

function StudyPagination({ label, page, pageCount, start, onPage }: {
  label: string; page: number; pageCount: number
  start: RefObject<HTMLElement | null>; onPage: (page: number) => void
}) {
  if (pageCount <= 1) return null

  function goToPage(nextPage: number) {
    onPage(nextPage)
    const heading = start.current
    heading?.focus({ preventScroll: true })
    heading?.scrollIntoView?.({ block: 'start' })
  }

  return <div className="table-pagination study-pagination" role="group" aria-label={label}>
    <button type="button" className="button" disabled={page === 1}
      onClick={() => goToPage(page - 1)}>Anterior</button>
    <span role="status">Página {page} de {pageCount}</span>
    <button type="button" className="button" disabled={page === pageCount}
      onClick={() => goToPage(page + 1)}>Próxima</button>
  </div>
}

export function Ranking({ study, subject, onTopic }: { study: Study; subject: string; onTopic: (topic: Topic) => void }) {
  const [page, setPage] = useState(1)
  const start = useRef<HTMLHeadingElement>(null)
  const pageCount = Math.max(1, Math.ceil(study.topics.length / topicsPerPage))
  const currentPage = Math.min(page, pageCount)
  const offset = (currentPage - 1) * topicsPerPage
  const topics = study.topics.slice(offset, offset + topicsPerPage)

  return <>
    <div className="stats">
      <div className="metric"><CalendarDays size={20} /><span>Edições</span><strong>{new Set(study.papers.map(paper => paper.edition)).size}</strong><small>{study.years.join(' · ') || 'Sem edições'}</small></div>
      <div className="metric"><BookOpen size={20} /><span>Cadernos oficiais</span><strong>{study.papers.length}</strong><small>Disponíveis no acervo</small></div>
      <div className="metric"><FileQuestion size={20} /><span>Questões classificadas</span><strong>{study.classified}</strong><small>De {study.total} catalogadas no recorte</small></div>
    </div>
    {(!subject && study.total < study.expected || study.classified < study.total || study.exam.note) && <aside className="coverage">
      <ClipboardList size={19} /><div><strong>Cobertura do catálogo</strong>
        {!subject && study.total < study.expected && <p>{study.total} de {study.expected} questões catalogadas. Frequências parciais.</p>}
        {study.classified < study.total && <p>{study.total - study.classified} questões sem tema entram apenas no total da matéria.</p>}
        {study.exam.note && <p>{study.exam.note}</p>}
      </div></aside>}
    <section className="panel">
      <div className="panel-head"><div>
        <h2 className="pagination-start" ref={start} tabIndex={-1}>Ranking de conteúdos</h2>
        <p>Questões do conteúdo ÷ total catalogado da matéria no recorte.</p>
      </div></div>
      {topics.length ? <div className="table-wrap"><table>
        <thead><tr><th scope="col">Conteúdo</th><th scope="col">Frequência</th><th scope="col">Anos</th><th scope="col">Tendência</th><th scope="col">Questões</th></tr></thead>
        <tbody>{topics.map((topic, index) => <tr key={topic.subject + ':' + topic.name}>
          <td><div className="topic-name"><span className="position">{String(offset + index + 1).padStart(2, '0')}</span>
            <div><strong>{topic.name}</strong><small>{topic.subject}</small></div></div></td>
          <td><div className="frequency"><strong>{percent.format(topic.percentage)}%</strong>
            <span className="bar" aria-hidden="true"><span style={{ width: topic.percentage + '%' }} /></span>
            <small>{topic.count} de {topic.total}</small></div></td>
          <td><div className="years">{topic.years.map(year => <span key={year}>{year}</span>)}</div></td>
          <td><span className={'trend ' + topic.trend}>{labels[topic.trend]}</span></td>
          <td><Tooltip text="Abrir as questões que cobram este conteúdo" placement="top-end">
            <button className="icon-button" aria-label={'Ver questões de ' + topic.name}
              onClick={() => onTopic(topic)}><ChevronRight size={20} /></button>
          </Tooltip></td>
        </tr>)}</tbody>
      </table></div> : <Empty>O catálogo ainda não tem conteúdos classificados neste recorte.</Empty>}
      <StudyPagination label="Paginação do ranking" page={currentPage} pageCount={pageCount} start={start} onPage={setPage} />
    </section>
  </>
}

export function Plan({ study, onTopic }: { study: Study; onTopic: (topic: Topic) => void }) {
  const pageSize = useSyncExternalStore(subscribeToPlanPageSize, getPlanPageSize)
  if (!study.topics.length) return <Empty>O plano aparece quando houver temas classificados neste recorte.</Empty>
  return <section className="plan-grid" aria-label="Etapas do plano de estudo">
    {priorities.map(({ id, title, detail }, index) => <PlanStage key={id} index={index}
      title={title} detail={detail} topics={study.topics.filter(topic => topic.priority === id)}
      pageSize={pageSize} onTopic={onTopic} />)}
  </section>
}

function PlanStage({ index, title, detail, topics, pageSize, onTopic }: {
  index: number; title: string; detail: string; topics: Topic[]; pageSize: number; onTopic: (topic: Topic) => void
}) {
  const [pageStart, setPageStart] = useState(0)
  const start = useRef<HTMLHeadingElement>(null)
  const headingId = useId()
  const pageCount = Math.max(1, Math.ceil(topics.length / pageSize))
  const currentPage = Math.min(Math.floor(pageStart / pageSize) + 1, pageCount)
  const offset = (currentPage - 1) * pageSize
  const visible = topics.slice(offset, offset + pageSize)

  return <section className="panel plan-card" aria-labelledby={headingId}>
    <span className={'step step-' + index}>{index + 1}</span>
    <h2 id={headingId} className="pagination-start" ref={start} tabIndex={-1}>{title}</h2>
    <p>{detail}</p>
    {visible.length ? <div className="plan-list">{visible.map(topic => <Tooltip
      key={topic.subject + ':' + topic.name} text="Abrir as questões que cobram este conteúdo">
      <button type="button" onClick={() => onTopic(topic)}>
        <span><strong>{topic.name}</strong><small>{topic.subject}</small></span>
        <span>{percent.format(topic.percentage)}%</span><ChevronRight size={16} aria-hidden="true" />
      </button>
    </Tooltip>)}</div> : <p>Sem conteúdos nesta etapa.</p>}
    <StudyPagination label={'Paginação da etapa ' + title} page={currentPage} pageCount={pageCount}
      start={start} onPage={next => setPageStart((next - 1) * pageSize)} />
  </section>
}

export function Archive({ study, onPaper }: { study: Study; onPaper: (paper: Paper) => void }) {
  return <section className="panel">
    <div className="panel-head"><div><h2>Cadernos e gabaritos</h2><p>{study.exam.board}</p></div>
      <External url={study.exam.archive_url}>Acervo da banca</External></div>
    {study.papers.length ? <div className="paper-list">{study.papers.map(paper => <article className="paper" key={paper.code}>
      <div className="paper-icon"><FileText size={22} /></div>
      <div className="paper-title"><small>{paper.edition} · {paper.phase}</small><h3>{paper.title}</h3>
        <p>{paper.question_count} de {paper.expected} questões no catálogo</p></div>
      <div className="actions">
        {paper.question_count > 0 && <Tooltip text="Ver as questões deste caderno" placement="top-end">
          <button className="button" onClick={() => onPaper(paper)}>Questões</button>
        </Tooltip>}
        <External url={paper.source_url}>Prova oficial</External>
        {paper.answer_url && <External url={paper.answer_url}>Gabarito</External>}
      </div>
    </article>)}</div> : <Empty>Este recorte ainda não tem cadernos catalogados.</Empty>}
  </section>
}

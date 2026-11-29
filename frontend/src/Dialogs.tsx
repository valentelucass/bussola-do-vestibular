import { useEffect, useRef, useState } from 'react'
import type { FormEvent, ReactNode } from 'react'
import { ExternalLink, X } from 'lucide-react'
import { examPath, request, useRequest } from './api'
import type { Exam, PaperReport, Question, Topic } from './api'
import { Tooltip } from './Tooltip'

export type QuestionQuery = { title: string; filters: Record<string, string> }

export function Empty({ children }: { children: ReactNode }) {
  return <div className="empty" role="status">{children}</div>
}

export function Loading({ error, retry, pendingText = 'Carregando catálogo…' }: {
  error?: string; retry: () => void; pendingText?: string
}) {
  return <Empty>{error ? <><p>{error}</p><button className="button" onClick={retry}>Tentar novamente</button></>
    : <p>{pendingText}</p>}</Empty>
}

export function External({ url, children }: { url: string; children: ReactNode }) {
  return <Tooltip text="Abre em uma nova aba" placement="top-end">
    <a className="button" href={url} target="_blank" rel="noreferrer">
      {children}<ExternalLink size={15} aria-hidden="true" />
    </a>
  </Tooltip>
}

export function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const dialog = ref.current
    dialog?.showModal()
    return () => dialog?.close()
  }, [])
  return <dialog className="dialog" ref={ref} aria-labelledby="dialog-title" onCancel={onClose}
    onClick={event => { if (event.target === event.currentTarget) onClose() }}>
    <div className="dialog-head">
      <h2 id="dialog-title">{title}</h2>
      <Tooltip text="Fechar janela" placement="bottom-end">
        <button className="icon-button" aria-label="Fechar" autoFocus onClick={onClose}><X size={21} /></button>
      </Tooltip>
    </div>
    <div className="dialog-body">{children}</div>
  </dialog>
}

export function Questions({ slug, query, onClose }: { slug: string; query: QuestionQuery; onClose: () => void }) {
  const { data, error, retry } = useRequest<Question[]>(examPath(slug, 'questions', query.filters))
  return <Modal title={query.title} onClose={onClose}>
    {data ? data.length ? <div className="question-list">{data.map(question => {
      const answerUrl = question.answer_url || (question.subject === 'Redação' ? null : question.paper.answer_url)
      return <article className="question" key={question.paper.code + ':' + question.number}>
        <p className="eyebrow">{question.paper.edition} · {question.paper.phase} · {question.subject}</p>
        <h3>{question.label || 'Questão ' + question.number} <small>· página {question.page}</small></h3>
        <details><summary>Ver questão</summary><p className="statement">{question.statement}</p></details>
        <div className="actions">
          <External url={question.paper.source_url.split('#')[0] + '#page=' + question.page}>Abrir página no PDF</External>
          {answerUrl && <External url={answerUrl}>Gabarito oficial</External>}
        </div>
        {question.answer && <details><summary>Mostrar resposta</summary><p>{question.answer}</p></details>}
      </article>
    })}</div> : <Empty>Nenhuma questão cadastrada neste recorte.</Empty> : <Loading error={error} retry={retry} />}
  </Modal>
}

export function UploadedQuestions({ projectId, report, topic, onClose }: {
  projectId: number; report: PaperReport; topic: Topic; onClose: () => void
}) {
  const matches = report.papers.flatMap(paper => paper.questions
    .filter(question => question.subject === topic.subject && question.topic === topic.name)
    .map(question => ({ paper, question })))
  return <Modal title={topic.name} onClose={onClose}>
    {matches.length ? <div className="question-list">{matches.map(({ paper, question }) =>
      <article className="question" key={paper.id + ':' + question.label}>
        <p className="eyebrow">{paper.title} · {paper.year} · {paper.phase}</p>
        <h3>Questão {question.label} <small>· página {question.page}</small></h3>
        <p className="statement">{question.statement}</p>
        <div className="actions">
          <a className="button" href={'/api/projects/' + projectId + '/papers/' + paper.id + '/file'}>Baixar original</a>
        </div>
      </article>)}</div> : <Empty>Nenhuma questão encontrada neste recorte.</Empty>}
  </Modal>
}

export function InstitutionImport({ name, onClose, onAdded }: { name: string; onClose: () => void; onAdded: (exam: Exam) => void }) {
  const [file, setFile] = useState<File>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!file || busy) return
    setBusy(true)
    setError('')
    try {
      const body: unknown = JSON.parse(await file.text())
      const exam = await request<Exam>('/exams/import', {
        method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body),
      })
      onAdded(exam)
    } catch (failure) {
      setError(failure instanceof SyntaxError ? 'O arquivo precisa ser um JSON válido.' :
        failure instanceof Error ? failure.message : 'Não foi possível importar.')
    } finally {
      setBusy(false)
    }
  }
  return <Modal onClose={onClose} title={'Adicionar ' + name}>
    <form className="import-form" onSubmit={submit}>
      <p>Use o catálogo JSON com a instituição, a banca, os links oficiais e as questões classificadas.</p>
      <a href="/modelo-catalogo.json" download>Baixar modelo de catálogo</a>
      <label>Arquivo do catálogo<input type="file" accept=".json,application/json" required
        onChange={event => setFile(event.target.files?.[0])} /></label>
      {error && <p className="error" role="alert">{error}</p>}
      <button className="button primary" disabled={!file || busy}>{busy ? 'Importando…' : 'Importar catálogo'}</button>
    </form>
  </Modal>
}

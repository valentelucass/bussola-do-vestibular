import { useEffect, useState } from 'react'
import {
  ArrowRight, BarChart3, ChevronDown, CloudDownload, Compass, FolderOpen, GraduationCap, LibraryBig,
  ListChecks, Moon, PanelLeftClose, PanelLeftOpen, Search, Sun, Upload,
} from 'lucide-react'
import { examPath, sendJson, useRequest } from './api'
import type { Exam, PaperReport, Project, Study, Topic } from './api'
import { Empty, InstitutionImport, Loading, Questions, UploadedQuestions } from './Dialogs'
import type { QuestionQuery } from './Dialogs'
import { Archive, Plan, Ranking, UploadedStudy } from './StudyViews'
import { Tooltip } from './Tooltip'
import { ProjectHome, ProjectPapers, Projects } from './ProjectWorkspace'
import { OfficialSources } from './OfficialSources'

const brandMark = `${import.meta.env.BASE_URL}bussola-origami-floresta.png`

type UploadStudyView = 'frequencia-envios' | 'plano-envios'
type View = 'projetos' | 'inicio' | 'escolha' | 'enviadas' | 'ranking' | 'plano' | 'provas' | UploadStudyView
const navigation = [
  { id: 'projetos', label: 'Projetos', hint: 'Crie ou abra um projeto', Icon: FolderOpen },
  { id: 'escolha', label: 'Acervo oficial', hint: 'Escolha uma banca para consultar', Icon: GraduationCap },
  { id: 'enviadas', label: 'Provas enviadas', hint: 'Analise arquivos do projeto', Icon: Upload },
  { id: 'frequencia-envios', label: 'Frequência dos envios', hint: 'Compare os conteúdos dos arquivos enviados', Icon: BarChart3 },
  { id: 'plano-envios', label: 'Plano dos envios', hint: 'Organize o estudo pelas provas enviadas', Icon: ListChecks },
  { id: 'ranking', label: 'Frequência', hint: 'Compare os conteúdos mais cobrados', Icon: BarChart3 },
  { id: 'plano', label: 'Plano de estudo', hint: 'Veja o que estudar primeiro', Icon: ListChecks },
  { id: 'provas', label: 'Provas oficiais', hint: 'Consulte cadernos e gabaritos', Icon: LibraryBig },
] as const
const titles = {
  ranking: 'O que mais cai', plano: 'Plano de estudo', provas: 'Provas oficiais',
  'frequencia-envios': 'Frequência das provas enviadas', 'plano-envios': 'Plano das provas enviadas',
}
const emptyFilters = { phase: '', subject: '' }
const isUploadStudy = (view: View): view is UploadStudyView => view === 'frequencia-envios' || view === 'plano-envios'
const normalize = (value: string) => value.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()

function Select({ label, hint, value, onChange, options, all }: {
  label: string; hint: string; value: string; onChange: (value: string) => void; options: string[]; all: string
}) {
  return <span className="select-wrap">
    <Tooltip text={hint} placement="bottom-start"><select aria-label={label} value={value}
      onChange={event => onChange(event.target.value)}>
      <option value="">{all}</option>{options.map(option => <option key={option}>{option}</option>)}
    </select></Tooltip>
    <ChevronDown size={15} aria-hidden="true" />
  </span>
}

export function App() {
  const catalog = useRequest<Exam[]>('/exams')
  const [added, setAdded] = useState<Exam[]>([])
  const [project, setProject] = useState<Project>()
  const [view, setView] = useState<View>('projetos')
  const [search, setSearch] = useState('')
  const [phase, setPhase] = useState('')
  const [subject, setSubject] = useState('')
  const [uploadFilters, setUploadFilters] = useState(emptyFilters)
  const [uploadReport, setUploadReport] = useState<PaperReport>()
  const [uploadedTopic, setUploadedTopic] = useState<Topic>()
  const [query, setQuery] = useState<QuestionQuery>()
  const [adding, setAdding] = useState(false)
  const [sources, setSources] = useState(false)
  const [officialRevision, setOfficialRevision] = useState(0)
  const [selectionError, setSelectionError] = useState('')
  const [selecting, setSelecting] = useState(false)
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem('bussola-sidebar') === 'collapsed')
  const [theme, setTheme] = useState<'light' | 'dark'>(() => {
    const saved = localStorage.getItem('bussola-theme')
    return saved === 'light' || saved === 'dark' ? saved : window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
  })
  useEffect(() => {
    document.documentElement.dataset.theme = theme
    localStorage.setItem('bussola-theme', theme)
  }, [theme])
  const exams = [...(catalog.data ?? []), ...added.filter(item => !catalog.data?.some(existing => existing.slug === item.slug))]
  const exam = exams.find(exam => exam.slug === project?.exam_slug)
  const filters = { phase, subject: view === 'provas' ? '' : subject }
  const studyView = view === 'ranking' || view === 'plano' || view === 'provas' ? view : null
  const uploadView = isUploadStudy(view) ? view : null
  const studyPage = studyView ?? uploadView
  const officialView = view === 'escolha' || !!studyView
  const studyState = useRequest<Study>(exam && studyView ? examPath(exam.slug, 'study', filters) : null)
  const study = studyState.data
  const uploadQuery = new URLSearchParams(Object.entries(uploadFilters).filter(([, value]) => value))
  const filteredUploads = useRequest<PaperReport>(project && uploadView && uploadQuery.size
    ? '/projects/' + project.id + '/uploads?' + uploadQuery : null)
  const uploadedStudy = uploadQuery.size ? filteredUploads.data : uploadReport
  const headerStudy = uploadView ? uploadedStudy : study
  const headerFilters = uploadView ? uploadFilters : filters
  const availablePages = navigation.filter(({ id }) => {
    if (id === 'projetos') return true
    if (isUploadStudy(id)) return project && (uploadReport?.total ?? 0) > 0
    return project && (id === 'escolha' || id === 'enviadas' || exam)
  })
  const themeLabel = theme === 'light' ? 'Ativar tema escuro' : 'Ativar tema claro'
  const sidebarLabel = collapsed ? 'Expandir menu' : 'Recolher menu'
  const matches = exams.filter(item => normalize([item.name, item.institution, item.board].join(' ')).includes(normalize(search.trim())))

  function show(next: View) {
    setQuery(undefined)
    setUploadedTopic(undefined)
    setSelectionError('')
    if (next === 'projetos') setProject(undefined)
    setView(next)
    window.scrollTo(0, 0)
  }

  function openProject(next: Project) {
    setProject(next)
    setSearch('')
    setPhase('')
    setSubject('')
    setUploadReport(undefined)
    setUploadFilters(emptyFilters)
    show('inicio')
  }

  async function selectBank(next: Exam) {
    if (!project || project.exam_slug === next.slug) return
    const selected = await sendJson<Project>('/projects/' + project.id + '/exam', 'PATCH', { exam_slug: next.slug })
    setProject(current => current?.id === selected.id ? selected : current)
    setPhase('')
    setSubject('')
  }

  async function choose(next: Exam, destination?: View) {
    if (selecting) return
    setSelecting(true)
    setSelectionError('')
    try {
      await selectBank(next)
      if (destination) show(destination)
    } catch (failure) {
      setSelectionError(failure instanceof Error ? failure.message : 'Falha ao selecionar a banca.')
    } finally {
      setSelecting(false)
    }
  }
  function openTopic(topic: Topic) {
    setQuery({ title: topic.name, filters: { phase, subject: topic.subject, topic: topic.name } })
  }
  function toggleSidebar() {
    setCollapsed(!collapsed)
    localStorage.setItem('bussola-sidebar', collapsed ? 'expanded' : 'collapsed')
  }

  return <div className={'shell' + (collapsed ? ' collapsed' : '')}>
    <aside className="sidebar" aria-label="Menu lateral">
      <Tooltip text={project ? 'Voltar ao início do projeto' : 'Voltar aos projetos'} placement="right">
        <button className="brand" aria-label="Bússola do Vestibular, início" onClick={() => show(project ? 'inicio' : 'projetos')}>
          <span className="brand-icon"><img src={brandMark} alt="" /></span>
          <span className="side-text">Bússola<small>DO VESTIBULAR</small></span>
        </button>
      </Tooltip>
      <nav aria-label="Navegação de estudo">
        <span className="nav-label side-text">{project?.name ?? 'ÁREA DE ESTUDO'}</span>
        {availablePages.map(({ id, label, hint, Icon }) => <Tooltip key={id} text={hint} placement="right">
          <button data-active={view === id} aria-label={label} aria-current={view === id ? 'page' : undefined}
            onClick={() => show(id)}>
            <Icon size={19} /><span className="side-text">{label}</span>
          </button>
        </Tooltip>)}
      </nav>
      <div className="sidebar-bottom">
        <Tooltip text={sidebarLabel} placement="right"><button aria-label={sidebarLabel}
          aria-expanded={!collapsed} onClick={toggleSidebar}>
          {collapsed ? <PanelLeftOpen size={19} /> : <PanelLeftClose size={19} />}<span className="side-text">{sidebarLabel}</span>
        </button></Tooltip>
      </div>
    </aside>
    <div className="workspace">
      <header className={studyPage ? 'topbar study-topbar' : 'topbar'}>
        {view === 'escolha' ? <strong>Acervo oficial</strong> : <h1 className="page-title">
          {studyPage ? titles[studyPage] : view === 'inicio' ? project?.name :
            view === 'enviadas' ? 'Provas enviadas' : 'Projetos'}
        </h1>}
        {studyPage && <div className="header-filters" role="group" aria-label="Filtros">
          <Select label="Fase" hint="Filtre pela fase da prova" value={headerFilters.phase}
            onChange={next => {
              if (uploadView) setUploadFilters({ phase: next, subject: '' })
              else { setPhase(next); setSubject('') }
            }}
            options={headerStudy?.phases ?? (headerFilters.phase ? [headerFilters.phase] : [])} all="Todas as fases" />
          {studyView !== 'provas' && <Select label="Matéria" hint="Filtre pela matéria" value={headerFilters.subject}
            onChange={next => uploadView ? setUploadFilters(current => ({ ...current, subject: next })) : setSubject(next)}
            options={headerStudy?.subjects ?? (headerFilters.subject ? [headerFilters.subject] : [])} all="Todas as matérias" />}
          {(headerFilters.phase || headerFilters.subject) && <button className="button clear"
            onClick={() => {
              if (uploadView) setUploadFilters(emptyFilters)
              else { setPhase(''); setSubject('') }
            }}>Limpar filtros</button>}
        </div>}
        <div className="topbar-actions">
          {project && officialView && <Tooltip text="Escolha a banca e puxe seus cadernos oficiais" placement="bottom-end">
            <button className="button official-search" aria-label="Buscar provas oficiais"
              disabled={!catalog.data} onClick={() => setSources(true)}>
              <CloudDownload size={17} /><span>Buscar provas oficiais</span>
            </button>
          </Tooltip>}
          {studyView && exam && <span className="select-wrap exam-switch">
            <GraduationCap className="exam-switch-icon" size={17} aria-hidden="true" />
            <Tooltip text="Trocar vestibular" placement="bottom-end">
              <select aria-label="Vestibular" value={exam.slug} aria-disabled={selecting}
                aria-describedby={selectionError ? 'exam-switch-error' : undefined}
                onChange={event => {
                  const next = exams.find(item => item.slug === event.target.value)
                  if (next) void choose(next)
                }}>
                {exams.map(item => <option value={item.slug} key={item.slug}>{item.name}</option>)}
              </select>
            </Tooltip>
            <ChevronDown size={15} aria-hidden="true" />
          </span>}
          <Tooltip text={themeLabel} placement="bottom-end">
            <button className="theme-toggle" onClick={() => setTheme(theme === 'light' ? 'dark' : 'light')}
              aria-label={themeLabel}>
              {theme === 'light' ? <Moon size={18} /> : <Sun size={18} />}
            </button>
          </Tooltip>
        </div>
      </header>
      <main className={view === 'inicio' ? 'content project-home-content' : 'content'}>
        {view === 'projetos' && <Projects onOpen={openProject} />}
        {view === 'inicio' && project && <ProjectHome
          onOfficial={() => show('escolha')} onUpload={() => show('enviadas')} />}
        {project && <ProjectPapers key={project.id} projectId={project.id} origin="uploads" visible={view === 'enviadas'}
          onReport={setUploadReport} onFrequency={() => show('frequencia-envios')} onPlan={() => show('plano-envios')} />}
        {view === 'escolha' && <div className="catalog-view">
          <section className="welcome" aria-labelledby="catalog-title">
            <div className="welcome-text">
              <h1 id="catalog-title">Escolha seu vestibular</h1>
              <p>Consulte as provas oficiais e descubra quais conteúdos priorizar.</p>
              <label className="catalog-search">
                <span>Buscar instituição</span>
                <span className="search">
                  <Search size={19} aria-hidden="true" />
                  <input type="search" value={search} onChange={event => setSearch(event.target.value)}
                    placeholder="Ex. Fuvest ou PUC-SP" />
                </span>
              </label>
            </div>
            <div aria-hidden="true" className="compass-art"><img src={brandMark} alt="" /></div>
          </section>
          <section className="catalog" aria-labelledby="institutions-title">
            <div className="section-head"><h2 id="institutions-title">Instituições</h2></div>
            {selectionError && <p className="error" role="alert">{selectionError}</p>}
            {catalog.data ? matches.length ? <div className="exam-grid">{matches.map(item => <button key={item.slug}
              type="button" className="exam-card" disabled={selecting} onClick={() => void choose(item, 'ranking')}>
              <span className="exam-card-top" aria-hidden="true">
                <span className="exam-icon"><GraduationCap size={22} /></span>
                <ArrowRight size={17} />
              </span>
              <strong>{item.name}</strong>
              <span className="exam-institution">{item.institution}</span>
              <small>{item.board}</small>
            </button>)}</div> : <Empty>
              <h3>Nenhum vestibular encontrado</h3><p>Adicione a instituição com o catálogo de provas oficiais.</p>
              <button className="button primary" onClick={() => setAdding(true)}>{search.trim() ? 'Adicionar ' + search.trim() : 'Adicionar instituição'}</button>
            </Empty> : <Loading error={catalog.error} retry={catalog.retry} />}
          </section>
        </div>}
        {studyView && <>
          {selectionError && <p className="error" id="exam-switch-error" role="alert">{selectionError}</p>}
          {study ? <>
            {view === 'ranking' && <Ranking study={study} subject={subject} onTopic={openTopic} />}
            {view === 'plano' && <Plan study={study} onTopic={openTopic} />}
            {view === 'provas' && <Archive study={study} onPaper={paper => setQuery({ title: paper.title, filters: { paper: paper.code } })} />}
            {view === 'provas' && project && <ProjectPapers key={project.id + ':' + exam?.slug + ':' + officialRevision}
              projectId={project.id} origin="official" />}
          </> : <Loading error={studyState.error} retry={studyState.retry} />}
        </>}
        {uploadView && (uploadedStudy
          ? <UploadedStudy view={uploadView} report={uploadedStudy} subject={uploadFilters.subject} onTopic={setUploadedTopic} />
          : <Loading error={filteredUploads.error} retry={filteredUploads.retry} pendingText="Carregando a análise das provas enviadas…" />)}
      </main>
      <footer className="app-footer">
        <div className="app-footer-brand">
          <img src={brandMark} alt="" width={22} height={22} />
          <span>© {new Date().getFullYear()} Bússola do Vestibular. Todos os direitos reservados.</span>
        </div>
        <span>Desenvolvido por <strong>Lucas (@valentelucass) e Tiago</strong></span>
      </footer>
    </div>
    {query && exam && <Questions slug={exam.slug} query={query} onClose={() => setQuery(undefined)} />}
    {uploadedTopic && project && uploadedStudy && <UploadedQuestions projectId={project.id} report={uploadedStudy}
      topic={uploadedTopic} onClose={() => setUploadedTopic(undefined)} />}
    {adding && <InstitutionImport name={search.trim() || 'instituição'} onClose={() => setAdding(false)}
      onAdded={item => { setAdded(items => [...items, item]); setAdding(false); setSearch(''); void choose(item, 'ranking') }} />}
    {sources && project && <OfficialSources project={project} exams={exams} onBank={selectBank}
      onSaved={() => setOfficialRevision(value => value + 1)} onClose={() => setSources(false)} />}
  </div>
}

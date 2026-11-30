// @vitest-environment jsdom

import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { App } from './App'
import type { Exam, PaperReport, Project, Study } from './api'

const exam: Exam = {
  slug: 'fuvest',
  name: 'Fuvest (USP)',
  institution: 'Universidade de São Paulo',
  board: 'FUVEST',
  archive_url: 'https://www.fuvest.br/acervo-vestibular/',
  note: '',
}

const study: Study = {
  exam,
  papers: [],
  phases: ['Objetiva', 'Discursiva'],
  subjects: ['Matemática'],
  years: [2026],
  total: 1,
  expected: 1,
  classified: 1,
  topics: [{
    subject: 'Matemática', name: 'Geometria plana', count: 1, total: 1, percentage: 100,
    years: [2026], trend: 'insuficiente', priority: 'primeiro',
  }],
}

const project: Project = { id: 7, name: 'Vestibulares 2027', exam_slug: null }
const report: PaperReport = { papers: [], phases: [], subjects: [], total: 0, classified: 0, topics: [] }

async function fixture(input: string, init?: RequestInit) {
  if (input === '/api/exams') return Response.json([exam])
  if (input === '/api/projects' && init?.method === 'POST') {
    return Response.json({ ...project, ...JSON.parse(String(init.body)) })
  }
  if (input === '/api/projects') return Response.json([project])
  if (input === '/api/projects/7/exam') return Response.json({ ...project, exam_slug: exam.slug })
  if (input.startsWith('/api/projects/7/sources?')) return Response.json({
    online: true, results: [{
      url: 'https://www.fuvest.br/prova-2026.pdf', title: 'Caderno V1 – 2026',
      year: 2026, phase: 'Objetiva', catalogued: true, matching_questions: 0,
    }],
  })
  if (input === '/api/projects/7/official/recent') return Response.json({ added: 4, duplicated: 0, failed: [] })
  if (input === '/api/projects/7/official' || input === '/api/projects/7/uploads') return Response.json(report)
  return Response.json(study)
}

const fetchCatalog = vi.fn(fixture)

beforeEach(() => {
  localStorage.clear()
  localStorage.setItem('bussola-theme', 'light')
  fetchCatalog.mockClear()
  vi.stubGlobal('fetch', fetchCatalog)
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  Object.defineProperties(HTMLDialogElement.prototype, {
    showModal: { configurable: true, value(this: HTMLDialogElement) { this.setAttribute('open', '') } },
    close: { configurable: true, value(this: HTMLDialogElement) { this.removeAttribute('open') } },
  })
})

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
  delete document.documentElement.dataset.theme
})

async function openProject() {
  fireEvent.click(await screen.findByRole('button', { name: project.name }))
}

async function chooseExam() {
  if (screen.queryByRole('heading', { name: 'Projetos' })) await openProject()
  const menu = within(screen.getByRole('navigation', { name: 'Navegação de estudo' }))
  fireEvent.click(menu.getByRole('button', { name: 'Acervo oficial' }))
  fireEvent.click(await screen.findByRole('button', { name: /Fuvest \(USP\)/ }))
  await screen.findByRole('heading', { name: 'Ranking de conteúdos' })
}

describe('organização das telas de estudo', () => {
  it('mantém o rodapé compartilhado depois do conteúdo ao navegar', async () => {
    render(<App />)
    const main = screen.getByRole('main')
    const footer = screen.getByRole('contentinfo')
    expect(main.nextElementSibling).toBe(footer)
    expect(footer.textContent).toMatch(/© \d{4} Bússola do Vestibular\. Todos os direitos reservados\./)
    expect(footer.textContent).toContain('Desenvolvido por Lucas (@valentelucass) e Tiago')

    await chooseExam()
    expect(screen.getByRole('contentinfo')).toBe(footer)
  })

  it('abre frequência, plano e questões dos arquivos enviados sem escolher uma banca', async () => {
    const sent = {
      papers: [{ id: 42, title: 'Prova de história', year: 2026, phase: 'Objetiva', format: 'pdf', source_url: null,
        questions: [{ label: '01', page: 1, statement: 'Enunciado da prova enviada.', subject: 'História', topic: 'República Velha' }] }],
      total: 1, classified: 1, phases: ['Objetiva'], subjects: ['História'],
      topics: [{ subject: 'História', topic: 'República Velha', count: 1, subject_total: 1, years: [2026],
        trend: 'insuficiente', priority: 'primeiro' }],
    }
    const fetch = vi.fn(async (input: string, init?: RequestInit) => {
      if (input === '/api/projects/7/uploads' && init?.method === 'POST') return Response.json(sent)
      if (input.startsWith('/api/projects/7/uploads?')) return Response.json(sent)
      return fixture(input, init)
    })
    vi.stubGlobal('fetch', fetch)
    render(<App />)
    await openProject()
    const menu = within(screen.getByRole('navigation'))
    expect(menu.queryByRole('button', { name: 'Frequência dos envios' })).toBeNull()
    fireEvent.click(menu.getByRole('button', { name: 'Provas enviadas' }))
    const form = within(screen.getByRole('region', { name: 'Adicionar provas' }))
    fireEvent.change(form.getByLabelText('Arquivos das provas'), {
      target: { files: [new File(['Prova'], 'prova.pdf')] },
    })
    fireEvent.change(form.getByRole('spinbutton', { name: 'Ano' }), { target: { value: '2026' } })
    fireEvent.change(form.getByRole('combobox', { name: 'Fase' }), { target: { value: 'Objetiva' } })
    fireEvent.click(form.getByRole('button', { name: 'Enviar e analisar' }))
    fireEvent.click(await within(screen.getByRole('main')).findByRole('button', { name: 'Ver frequência' }))
    expect(screen.getByRole('heading', { name: 'Frequência das provas enviadas' })).toBeTruthy()
    const header = within(screen.getByRole('banner'))
    expect(header.queryByRole('combobox', { name: 'Vestibular' })).toBeNull()
    fireEvent.change(header.getByRole('combobox', { name: 'Fase' }), { target: { value: 'Objetiva' } })
    fireEvent.click(await screen.findByRole('button', { name: 'Ver questões de República Velha' }))
    const modal = within(screen.getByRole('dialog', { name: 'República Velha' }))
    expect(modal.getByText('Enunciado da prova enviada.')).toBeTruthy()
    expect(modal.getByRole('link', { name: 'Baixar original' }).getAttribute('href')).toBe('/api/projects/7/papers/42/file')
    fireEvent.click(modal.getByRole('button', { name: 'Fechar' }))
    fireEvent.click(menu.getByRole('button', { name: 'Plano dos envios' }))
    expect(screen.getByRole('heading', { name: 'Plano das provas enviadas' })).toBeTruthy()
    expect(await screen.findByRole('heading', { name: 'Estude primeiro' })).toBeTruthy()
    expect(fetch.mock.calls.map(([url]) => url)).toContain('/api/projects/7/uploads?phase=Objetiva')
    expect(fetch.mock.calls.some(([url]) => url.includes('/study?') || url.includes('/official'))).toBe(false)
  })

  it('mantém a barra lateral e omite as páginas sem acesso', async () => {
    render(<App />)
    const menu = within(screen.getByRole('navigation', { name: 'Navegação de estudo' }))
    expect(menu.getAllByRole('button').map(button => button.getAttribute('aria-label'))).toEqual(['Projetos'])
    expect(screen.getByRole('heading', { name: 'Novo projeto' })).toBeTruthy()

    await openProject()
    expect(menu.getAllByRole('button').map(button => button.getAttribute('aria-label')))
      .toEqual(['Projetos', 'Acervo oficial', 'Provas enviadas'])

    await chooseExam()
    expect(menu.getAllByRole('button').map(button => button.getAttribute('aria-label')))
      .toEqual(['Projetos', 'Acervo oficial', 'Provas enviadas', 'Frequência', 'Plano de estudo', 'Provas oficiais'])

    fireEvent.click(menu.getByRole('button', { name: 'Acervo oficial' }))
    expect(screen.getByRole('heading', { name: 'Escolha seu vestibular' })).toBeTruthy()
    expect(menu.getByRole('button', { name: 'Frequência' })).toBeTruthy()
  })

  it('troca o vestibular pelo seletor no cabeçalho e mantém a página de estudo aberta', async () => {
    const nextExam: Exam = { ...exam, slug: 'mackenzie', name: 'Mackenzie', board: 'Mackenzie' }
    const fetch = vi.fn(async (input: string, init?: RequestInit) => {
      if (input === '/api/exams') return Response.json([exam, nextExam])
      if (input === '/api/projects/7/exam') {
        const { exam_slug } = JSON.parse(String(init?.body))
        return Response.json({ ...project, exam_slug })
      }
      if (input.startsWith('/api/exams/mackenzie/study?')) return Response.json({
        ...study, exam: nextExam, topics: [{ ...study.topics[0], name: 'Geometria espacial' }],
      })
      return fixture(input, init)
    })
    vi.stubGlobal('fetch', fetch)
    render(<App />)
    await chooseExam()
    const menu = within(screen.getByRole('navigation'))
    fireEvent.click(menu.getByRole('button', { name: 'Plano de estudo' }))
    const header = within(screen.getByRole('banner'))
    const select = header.getByRole<HTMLSelectElement>('combobox', { name: 'Vestibular' })
    expect(select.value).toBe(exam.slug)
    fireEvent.change(select, { target: { value: nextExam.slug } })
    expect(await screen.findByText('Geometria espacial')).toBeTruthy()
    expect(header.getByRole('heading', { name: 'Plano de estudo' })).toBeTruthy()
    expect(select.value).toBe(nextExam.slug)
    expect(screen.queryByRole('heading', { name: 'Escolha seu vestibular' })).toBeNull()
    expect(fetch).toHaveBeenCalledWith('/api/projects/7/exam', expect.objectContaining({
      body: JSON.stringify({ exam_slug: nextExam.slug }),
    }))
  })

  it('mantém os títulos e os filtros de cada tela no cabeçalho', async () => {
    render(<App />)
    await chooseExam()
    const header = within(screen.getByRole('banner'))
    const menu = within(screen.getByRole('navigation', { name: 'Navegação de estudo' }))
    const main = within(screen.getByRole('main'))

    expect(header.getByRole('heading', { name: 'O que mais cai' })).toBeTruthy()
    const phase = header.getByRole<HTMLSelectElement>('combobox', { name: 'Fase' })
    const subject = header.getByRole<HTMLSelectElement>('combobox', { name: 'Matéria' })
    expect(main.queryByRole('combobox')).toBeNull()
    expect(main.queryByRole('group', { name: 'Paginação do ranking' })).toBeNull()
    fireEvent.change(phase, { target: { value: 'Discursiva' } })
    await header.findByRole('option', { name: 'Matemática' })
    fireEvent.change(subject, { target: { value: 'Matemática' } })
    await waitFor(() => expect(fetchCatalog.mock.calls.map(([url]) => url))
      .toContain('/api/exams/fuvest/study?phase=Discursiva&subject=Matem%C3%A1tica'))

    fireEvent.click(menu.getByRole('button', { name: 'Plano de estudo' }))
    expect(header.getByRole('heading', { name: 'Plano de estudo' })).toBeTruthy()
    expect(header.getByRole<HTMLSelectElement>('combobox', { name: 'Matéria' }).value).toBe('Matemática')

    fireEvent.click(menu.getByRole('button', { name: 'Provas oficiais' }))
    expect(header.getByRole('heading', { name: 'Provas oficiais' })).toBeTruthy()
    expect(header.getByRole<HTMLSelectElement>('combobox', { name: 'Fase' }).value).toBe('Discursiva')
    expect(header.queryByRole('combobox', { name: 'Matéria' })).toBeNull()

    fireEvent.click(header.getByRole('button', { name: 'Limpar filtros' }))
    expect(header.getByRole<HTMLSelectElement>('combobox', { name: 'Fase' }).value).toBe('')
  })

  it('pagina o ranking sem reiniciar a posição e volta à primeira página ao filtrar', async () => {
    const topics = Array.from({ length: 17 }, (_, index) => ({
      ...study.topics[0], name: 'Conteúdo ' + (index + 1), percentage: 100 - index,
    }))
    vi.stubGlobal('fetch', vi.fn(async (input: string, init?: RequestInit) =>
      input.includes('/exams/fuvest/study?') ? Response.json({ ...study, topics }) : fixture(input, init),
    ))
    render(<App />)
    await chooseExam()

    const pager = screen.getByRole('group', { name: 'Paginação do ranking' })
    const prev = within(pager).getByRole<HTMLButtonElement>('button', { name: 'Anterior' })
    const next = within(pager).getByRole<HTMLButtonElement>('button', { name: 'Próxima' })
    expect(prev.disabled).toBe(true)
    expect(screen.getAllByRole('row')).toHaveLength(17)
    expect(screen.queryByText('Conteúdo 16')).toBeNull()

    fireEvent.click(next)
    expect(within(pager).getByRole('status').textContent).toBe('Página 2 de 2')
    expect(next.disabled).toBe(true)
    const firstRow = screen.getByRole('row', { name: /Conteúdo 16/ })
    expect(within(firstRow).getByText('16')).toBeTruthy()
    expect(screen.getAllByRole('row')).toHaveLength(4)

    fireEvent.click(prev)
    expect(screen.getByText('Conteúdo 1')).toBeTruthy()
    fireEvent.click(next)
    fireEvent.change(within(screen.getByRole('banner')).getByRole('combobox', { name: 'Fase' }),
      { target: { value: 'Discursiva' } })
    expect(await screen.findByText('Página 1 de 2')).toBeTruthy()
    expect(screen.getByText('Conteúdo 1')).toBeTruthy()
  })

  it('mostra a descrição do botão com mouse ou teclado e permite dispensá-la', async () => {
    render(<App />)
    await chooseExam()
    const button = screen.getByRole('button', { name: 'Ver questões de Geometria plana' })
    const description = 'Abrir as questões que cobram este conteúdo'

    fireEvent.pointerOver(button, { pointerType: 'mouse' })
    const tooltip = screen.getByRole('tooltip')
    expect(tooltip.textContent).toBe(description)
    expect(button.getAttribute('aria-describedby')).toBe(tooltip.id)
    fireEvent.keyDown(button, { key: 'Escape' })
    expect(screen.queryByRole('tooltip')).toBeNull()

    fireEvent.pointerOut(button, { pointerType: 'mouse' })
    act(() => button.focus())
    expect(screen.getByRole('tooltip').textContent).toBe(description)
    act(() => button.blur())
    expect(screen.queryByRole('tooltip')).toBeNull()
  })

  it('cria um projeto na primeira tela e consulta as origens separadamente', async () => {
    render(<App />)
    fireEvent.change(screen.getByRole('textbox', { name: 'Nome do projeto' }),
      { target: { value: 'Meu projeto' } })
    fireEvent.click(screen.getByRole('button', { name: 'Criar projeto' }))
    expect(await screen.findByRole('heading', { name: 'Meu projeto' })).toBeTruthy()
    const menu = within(screen.getByRole('navigation'))
    fireEvent.click(menu.getByRole('button', { name: 'Provas enviadas' }))
    expect(await screen.findByText('As provas enviadas aparecem aqui.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Buscar provas oficiais' })).toBeNull()
    expect(fetchCatalog).toHaveBeenCalledWith('/api/projects/7/uploads', expect.any(Object))

    fireEvent.click(menu.getByRole('button', { name: 'Acervo oficial' }))
    const header = within(screen.getByRole('banner'))
    fireEvent.click(await header.findByRole('button', { name: 'Buscar provas oficiais' }))
    const dialog = within(screen.getByRole('dialog', { name: 'Buscar provas oficiais' }))
    const button = dialog.getByRole<HTMLButtonElement>('button', { name: 'Buscar na internet' })
    expect(button.disabled).toBe(true)
    fireEvent.change(dialog.getByRole('combobox', { name: 'Banca' }), { target: { value: exam.slug } })
    fireEvent.change(dialog.getByRole('textbox'), { target: { value: '2026' } })
    fireEvent.click(button)
    expect(await dialog.findByText('Caderno V1 – 2026')).toBeTruthy()
    expect(fetchCatalog).toHaveBeenCalledWith('/api/projects/7/exam', expect.objectContaining({ method: 'PATCH' }))
    expect(fetchCatalog).toHaveBeenCalledWith('/api/projects/7/sources?q=2026', undefined)
    expect(screen.queryByText('As provas enviadas aparecem aqui.')).toBeNull()
    fireEvent.click(dialog.getByRole('button', { name: 'Puxar mais recentes' }))
    expect(await dialog.findByText('4 cadernos guardados · 0 já estavam no projeto')).toBeTruthy()
    expect(fetchCatalog).toHaveBeenCalledWith('/api/projects/7/official/recent', expect.objectContaining({ method: 'POST' }))
  })

  it('mantém a criação disponível e permite recuperar a lista de projetos', async () => {
    let projectRequests = 0
    vi.stubGlobal('fetch', vi.fn(async (input: string, init?: RequestInit) => {
      if (input === '/api/projects' && ++projectRequests === 1) return new Response(null, { status: 503 })
      return fixture(input, init)
    }))
    render(<App />)

    const creation = within(screen.getByRole('region', { name: 'Novo projeto' }))
    const projects = within(screen.getByRole('region', { name: 'Meus projetos' }))
    const retry = await projects.findByRole('button', { name: 'Tentar novamente' })
    expect(projects.getByRole('status').textContent).toContain('Não foi possível carregar seus projetos.')
    fireEvent.change(creation.getByRole('textbox', { name: 'Nome do projeto' }),
      { target: { value: 'Revisão do semestre' } })
    expect(creation.getByRole<HTMLButtonElement>('button', { name: 'Criar projeto' }).disabled).toBe(false)

    fireEvent.click(retry)
    const list = within(await projects.findByRole('list', { name: 'Projetos salvos' }))
    const savedProject = list.getByRole('button', { name: project.name })
    fireEvent.click(savedProject)
    expect(await screen.findByRole('heading', { name: project.name })).toBeTruthy()
  })

  it('abre as duas origens pelos painéis do início do projeto', async () => {
    render(<App />)
    await openProject()

    const choices = within(screen.getByRole('region', { name: 'Como você quer estudar?' }))
    fireEvent.click(choices.getByRole('button', { name: 'Acervo oficial' }))
    expect(await screen.findByRole('heading', { name: 'Escolha seu vestibular' })).toBeTruthy()

    fireEvent.click(screen.getByRole('button', { name: 'Bússola do Vestibular, início' }))
    const home = within(screen.getByRole('region', { name: 'Como você quer estudar?' }))
    fireEvent.click(home.getByRole('button', { name: 'Provas enviadas' }))
    expect(await screen.findByRole('heading', { name: 'Nenhuma prova enviada' })).toBeTruthy()
  })

  it('filtra o acervo pelo campo do cabeçalho e oferece importação sem resultados', async () => {
    render(<App />)
    await openProject()
    const home = within(screen.getByRole('region', { name: 'Como você quer estudar?' }))
    fireEvent.click(home.getByRole('button', { name: 'Acervo oficial' }))

    const intro = within(screen.getByRole('region', { name: 'Escolha seu vestibular' }))
    const institutions = within(screen.getByRole('region', { name: 'Instituições' }))
    const search = intro.getByRole('searchbox', { name: 'Buscar instituição' })
    fireEvent.change(search, { target: { value: 'Sao Paulo' } })
    expect(await institutions.findByRole('button', { name: /Fuvest/ })).toBeTruthy()

    fireEvent.change(search, { target: { value: 'Universidade Teste' } })
    expect(institutions.getByRole('heading', { name: 'Nenhum vestibular encontrado' })).toBeTruthy()
    fireEvent.click(institutions.getByRole('button', { name: 'Adicionar Universidade Teste' }))
    expect(screen.getByRole('dialog', { name: 'Adicionar Universidade Teste' })).toBeTruthy()
  })

  it('mantém o arquivo selecionado em caso de falha e confirma o envio bem-sucedido', async () => {
    const saved: PaperReport = {
      ...report,
      papers: [{ id: 42, title: 'Prova piloto', year: 2026, phase: 'Objetiva',
        format: 'txt', source_url: null, questions: [] }],
    }
    let attempts = 0
    const upload = vi.fn(async (input: string, init?: RequestInit) => {
      if (input === '/api/projects/7/uploads' && init?.method === 'POST') {
        if (++attempts === 1) return Response.json({ message: 'Tente enviar novamente.' }, { status: 503 })
        return Response.json(saved)
      }
      return fixture(input, init)
    })
    vi.stubGlobal('fetch', upload)
    render(<App />)
    await openProject()
    const menu = within(screen.getByRole('navigation'))
    fireEvent.click(menu.getByRole('button', { name: 'Provas enviadas' }))

    const form = within(screen.getByRole('region', { name: 'Adicionar provas' }))
    const send = form.getByRole<HTMLButtonElement>('button', { name: 'Enviar e analisar' })
    expect(send.disabled).toBe(true)
    fireEvent.change(form.getByLabelText('Arquivos das provas'), {
      target: { files: [new File(['1. Questão'], 'prova-piloto.txt', { type: 'text/plain' })] },
    })
    expect(form.getByText('prova-piloto.txt')).toBeTruthy()
    fireEvent.change(form.getByRole('spinbutton', { name: 'Ano' }), { target: { value: '2026' } })
    fireEvent.change(form.getByRole('combobox', { name: 'Fase' }), { target: { value: 'Objetiva' } })
    expect(send.disabled).toBe(false)
    fireEvent.click(send)
    expect(await form.findByRole('alert')).toHaveProperty('textContent', 'Tente enviar novamente.')
    expect(form.getByText('prova-piloto.txt')).toBeTruthy()
    const retry = form.getByRole<HTMLButtonElement>('button', { name: 'Tentar novamente' })
    expect(retry.disabled).toBe(false)

    fireEvent.click(retry)
    expect(await form.findByText('1 prova analisada.')).toBeTruthy()
    expect(await screen.findByRole('heading', { name: 'Prova piloto' })).toBeTruthy()
    expect(form.getByText('Analisado')).toBeTruthy()
    expect(form.getByRole<HTMLButtonElement>('button', { name: 'Enviar e analisar' }).disabled).toBe(true)
    const requestBody = upload.mock.calls.find(([, init]) => init?.method === 'POST')?.[1]?.body
    expect(requestBody).toBeInstanceOf(FormData)
    if (requestBody instanceof FormData) {
      expect(requestBody.get('year')).toBe('2026')
      expect(requestBody.get('phase')).toBe('Objetiva')
    }
  })

})

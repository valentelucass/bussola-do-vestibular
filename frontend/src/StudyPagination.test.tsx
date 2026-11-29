// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { Plan, Ranking } from './StudyViews'
import type { Priority, Study, Topic } from './api'

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

function topics(prefix: string, priority: Priority, count: number): Topic[] {
  return Array.from({ length: count }, (_, index) => ({
    name: prefix + ' ' + (index + 1), subject: 'Matemática', priority,
    count: count - index, total: 20, percentage: 100 - index, years: [2026], trend: 'insuficiente',
  }))
}

function catalog(items: Topic[]): Study {
  return {
    exam: { name: 'Vestibular teste', slug: 'teste', institution: 'Teste', board: 'Teste', archive_url: '', note: '' },
    topics: items, papers: [], years: [2026], subjects: ['Matemática'], phases: [],
    total: 20, classified: 20, expected: 20,
  }
}

it('coloca a paginação depois da tabela e leva o foco ao início da página seguinte', () => {
  render(<Ranking subject="Matemática" study={catalog(topics('Tema', 'primeiro', 16))} onTopic={vi.fn()} />)

  const table = screen.getByRole('table')
  const pager = screen.getByRole('group', { name: 'Paginação do ranking' })
  expect(table.compareDocumentPosition(pager) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  expect(screen.queryByRole('button', { name: 'Ver questões de Tema 16' })).toBeNull()

  fireEvent.click(within(pager).getByRole('button', { name: 'Próxima' }))
  expect(within(pager).getByRole('status').textContent).toBe('Página 2 de 2')
  expect(screen.getByRole('button', { name: 'Ver questões de Tema 16' })).toBeTruthy()
  expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Ranking de conteúdos' }))
})

it('pagina cada etapa de forma independente, com os controles no próprio painel', () => {
  const items = [...topics('Prioridade', 'primeiro', 8), ...topics('Reforço', 'reforco', 2), ...topics('Revisão', 'depois', 13)]
  const onTopic = vi.fn()
  render(<Plan study={catalog(items)} onTopic={onTopic} />)

  const first = within(screen.getByRole('region', { name: 'Estude primeiro' }))
  const second = within(screen.getByRole('region', { name: 'Reforce em seguida' }))
  const third = within(screen.getByRole('region', { name: 'Deixe para depois' }))
  const firstPager = first.getByRole('group', { name: 'Paginação da etapa Estude primeiro' })
  const thirdPager = third.getByRole('group', { name: 'Paginação da etapa Deixe para depois' })
  const lastTopic = first.getByRole('button', { name: /Prioridade 6/ })
  expect(lastTopic.compareDocumentPosition(firstPager) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  expect(second.queryByRole('group')).toBeNull()

  fireEvent.click(within(firstPager).getByRole('button', { name: 'Próxima' }))
  expect(within(firstPager).getByRole('status').textContent).toBe('Página 2 de 2')
  expect(document.activeElement).toBe(first.getByRole('heading', { name: 'Estude primeiro' }))
  expect(first.getByText('Prioridade 7')).toBeTruthy()
  expect(second.getByText('Reforço 1')).toBeTruthy()
  expect(within(thirdPager).getByRole('status').textContent).toBe('Página 1 de 3')
  expect(third.getByText('Revisão 1')).toBeTruthy()

  fireEvent.click(within(thirdPager).getByRole('button', { name: 'Próxima' }))
  expect(within(thirdPager).getByRole('status').textContent).toBe('Página 2 de 3')
  fireEvent.click(third.getByRole('button', { name: /Revisão 7/ }))
  expect(onTopic).toHaveBeenCalledWith(items.find(topic => topic.name === 'Revisão 7'))

  fireEvent.click(within(firstPager).getByRole('button', { name: 'Anterior' }))
  expect(first.getByText('Prioridade 1')).toBeTruthy()
  expect(third.getByText('Revisão 7')).toBeTruthy()
})

it('dispensa a paginação quando o plano cabe em uma página', () => {
  render(<Plan study={catalog(topics('Tema', 'primeiro', 6))} onTopic={vi.fn()} />)
  expect(screen.queryByRole('group', { name: /Paginação da etapa/ })).toBeNull()
  expect(screen.getAllByRole('button')).toHaveLength(6)
})

it('mostra mais temas por etapa quando a tela tem largura e altura disponíveis', () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
  const items = [...topics('Prioridade', 'primeiro', 11), ...topics('Reforço', 'reforco', 11), ...topics('Revisão', 'depois', 11)]
  render(<Plan study={catalog(items)} onTopic={vi.fn()} />)

  const first = within(screen.getByRole('region', { name: 'Estude primeiro' }))
  const pager = first.getByRole('group', { name: 'Paginação da etapa Estude primeiro' })
  expect(first.getAllByText(/^Prioridade \d+$/)).toHaveLength(10)
  expect(first.queryByText('Prioridade 11')).toBeNull()
  fireEvent.click(within(pager).getByRole('button', { name: 'Próxima' }))
  expect(first.getAllByText(/^Prioridade \d+$/)).toHaveLength(1)
  expect(first.getByText('Prioridade 11')).toBeTruthy()
})

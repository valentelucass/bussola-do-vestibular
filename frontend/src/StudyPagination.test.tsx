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

it('pagina as três etapas em conjunto com os controles após o plano', () => {
  const items = [...topics('Prioridade', 'primeiro', 8), ...topics('Reforço', 'reforco', 2), ...topics('Revisão', 'depois', 7)]
  const onTopic = vi.fn()
  render(<Plan study={catalog(items)} onTopic={onTopic} />)

  const stages = screen.getByRole('region', { name: 'Etapas do plano de estudo' })
  const pager = screen.getByRole('group', { name: 'Paginação do plano de estudo' })
  expect(stages.compareDocumentPosition(pager) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  expect(within(stages).getAllByRole('button')).toHaveLength(14)
  expect(within(stages).queryByText('Prioridade 7')).toBeNull()

  fireEvent.click(within(pager).getByRole('button', { name: 'Próxima' }))
  expect(within(pager).getByRole('status').textContent).toBe('Página 2 de 2')
  expect(document.activeElement).toBe(stages)
  expect(within(stages).getAllByRole('button')).toHaveLength(3)
  fireEvent.click(within(stages).getByRole('button', { name: /Revisão 7/ }))
  expect(onTopic).toHaveBeenCalledWith(items.at(-1))

  fireEvent.click(within(pager).getByRole('button', { name: 'Anterior' }))
  expect(within(stages).getByText('Prioridade 1')).toBeTruthy()
})

it('dispensa a paginação quando o plano cabe em uma página', () => {
  render(<Plan study={catalog(topics('Tema', 'primeiro', 6))} onTopic={vi.fn()} />)
  expect(screen.queryByRole('group', { name: 'Paginação do plano de estudo' })).toBeNull()
  expect(screen.getAllByRole('button')).toHaveLength(6)
})

it('mostra mais temas por etapa quando a tela tem largura e altura disponíveis', () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
  const items = [...topics('Prioridade', 'primeiro', 11), ...topics('Reforço', 'reforco', 11), ...topics('Revisão', 'depois', 11)]
  render(<Plan study={catalog(items)} onTopic={vi.fn()} />)

  const stages = screen.getByRole('region', { name: 'Etapas do plano de estudo' })
  const pager = screen.getByRole('group', { name: 'Paginação do plano de estudo' })
  expect(within(stages).getAllByRole('button')).toHaveLength(30)
  expect(within(stages).queryByText('Prioridade 11')).toBeNull()
  fireEvent.click(within(pager).getByRole('button', { name: 'Próxima' }))
  expect(within(stages).getAllByRole('button')).toHaveLength(3)
  expect(within(stages).getByText('Prioridade 11')).toBeTruthy()
})

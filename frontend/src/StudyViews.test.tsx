// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { Ranking } from './StudyViews'
import type { Study, Topic } from './api'

afterEach(cleanup)

it('agrupa todos os conteúdos por matéria e mantém as questões vinculadas ao tema', () => {
  const topic = (subject: string, name: string, count: number): Topic => ({
    subject, name, count, total: 10, percentage: count * 10,
    trend: 'todos', years: [2026], priority: 'primeiro',
  })
  const republica = topic('História', 'República Velha', 8)
  const study: Study = {
    exam: { slug: 'teste', name: 'Vestibular teste', institution: 'Teste', board: 'Teste', archive_url: '', note: '' },
    papers: [], phases: [], subjects: ['Geografia', 'História', 'Português'], years: [2026],
    total: 30, expected: 30, classified: 30,
    topics: [
      topic('Português', 'Interpretação de texto', 9),
      republica,
      topic('Português', 'Gramática', 1),
      topic('Geografia', 'Hidrografia', 8),
      topic('História', 'Ditadura militar', 2),
    ],
  }
  const onTopic = vi.fn()
  render(<Ranking study={study} subject="" onTopic={onTopic} />)
  const groups = screen.getAllByRole('rowgroup', { name: /Geografia|História|Português/ })
  expect(groups.map(group => group.getAttribute('aria-label'))).toEqual(['Geografia', 'História', 'Português'])
  expect(within(groups[1]).getAllByRole('row').slice(1).map(row => within(row).getByRole('rowheader').textContent))
    .toEqual(['01República Velha', '02Ditadura militar'])
  expect(within(groups[2]).getByRole('row', { name: /Gramática/ })).toBeTruthy()
  fireEvent.click(within(groups[1]).getByRole('button', { name: 'Ver questões de República Velha' }))
  expect(onTopic).toHaveBeenCalledWith(republica)
})

// @vitest-environment jsdom

import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ProjectPapers } from './ProjectWorkspace'
import type { PaperReport } from './api'

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

it('mostra análise e arquivos juntos quando o relatório chega e preserva o formulário em uso', async () => {
  let respond: (response: Response) => void = () => {}
  vi.stubGlobal('fetch', vi.fn(() => new Promise<Response>(resolve => { respond = resolve })))
  const report = {
    papers: [{
      id: 42, title: 'Caderno teste', year: 2026, phase: 'Objetiva', format: 'txt', source_url: null,
      questions: [{ label: '1', page: 1, statement: 'Calcule a área.', subject: 'Matemática', topic: 'Geometria plana' }],
    }],
    total: 1, classified: 1, phases: ['Objetiva'], subjects: ['Matemática'],
    topics: [{
      subject: 'Matemática', topic: 'Geometria plana', count: 1, subject_total: 1, years: [2026],
      trend: 'insuficiente' as const, priority: 'primeiro' as const,
    }],
  }
  render(<ProjectPapers projectId={7} origin="uploads" />)

  const year = screen.getByRole<HTMLInputElement>('spinbutton', { name: 'Ano' })
  fireEvent.change(year, { target: { value: '2026' } })
  expect(screen.queryByRole('region', { name: 'Resultados das provas enviadas' })).toBeNull()

  await act(async () => respond(Response.json(report satisfies PaperReport)))

  const results = within(await screen.findByRole('region', { name: 'Resultados das provas enviadas' }))
  const analysis = within(results.getByRole('region', { name: 'Análise das provas enviadas' }))
  const files = within(results.getByRole('region', { name: 'Arquivos enviados' }))
  expect(analysis.getByText('Geometria plana')).toBeTruthy()
  expect(files.getByRole('link', { name: 'Baixar original' }).getAttribute('href')).toBe('/api/projects/7/papers/42/file')
  expect(screen.getByRole('spinbutton', { name: 'Ano' })).toBe(year)
  expect(year.value).toBe('2026')

  const refresh = vi.fn(async () => Response.json({ ...report, classified: 0, topics: [] }))
  vi.stubGlobal('fetch', refresh)
  fireEvent.click(files.getByRole('button', { name: 'Reanalisar Caderno teste' }))
  expect(await files.findByText('Análise atualizada.')).toBeTruthy()
  expect(refresh).toHaveBeenCalledWith('/api/projects/7/uploads/42/analysis', { method: 'POST' })
  expect(analysis.queryByText('Geometria plana')).toBeNull()
  expect(files.getByRole('link', { name: 'Baixar original' })).toBeTruthy()
})

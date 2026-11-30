// @vitest-environment jsdom

import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ProjectPapers } from './ProjectWorkspace'
import type { PaperReport } from './api'

const report: PaperReport = { papers: [], phases: [], subjects: [], total: 0, classified: 0, topics: [] }

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

it('avança o progresso com as respostas da análise e permite reenviar só o arquivo que falhou', async () => {
  const uploads: { data: FormData; resolve: (response: Response) => void }[] = []
  vi.stubGlobal('fetch', vi.fn((_path: string, init?: RequestInit) =>
    init?.method === 'POST'
      ? new Promise<Response>(resolve => uploads.push({ data: init.body as FormData, resolve }))
      : Promise.resolve(Response.json(report)),
  ))
  const { rerender } = render(<ProjectPapers projectId={7} origin="uploads" />)
  const form = within(screen.getByRole('region', { name: 'Adicionar provas' }))
  const filePicker = form.getByLabelText<HTMLInputElement>('Arquivos das provas')
  expect(filePicker.multiple).toBe(true)
  fireEvent.change(filePicker, { target: { files: [new File(['Prova A'], 'a.txt')] } })
  fireEvent.change(filePicker, { target: { files: [new File(['Prova B'], 'b.txt')] } })
  fireEvent.change(form.getByRole('spinbutton', { name: 'Ano' }), { target: { value: '2026' } })
  fireEvent.change(form.getByRole('combobox', { name: 'Fase' }), { target: { value: 'Objetiva' } })
  fireEvent.click(form.getByLabelText('Editar ano e fase de b.txt'))
  fireEvent.change(form.getByLabelText('Ano de b.txt'), { target: { value: '2025' } })
  fireEvent.change(form.getByLabelText('Fase de b.txt'), { target: { value: 'Discursiva' } })
  fireEvent.click(form.getByRole('button', { name: 'Enviar e analisar' }))

  const progress = form.getByRole<HTMLProgressElement>('progressbar', { name: 'Progresso da análise' })
  expect(progress.max).toBe(2)
  expect(progress.value).toBe(0)
  expect(form.getByText('Enviando e analisando a.txt')).toBeTruthy()
  expect(uploads).toHaveLength(1)
  expect((uploads[0].data.get('file') as File).name).toBe('a.txt')
  expect(uploads[0].data.get('year')).toBe('2026')
  expect(uploads[0].data.get('phase')).toBe('Objetiva')

  rerender(<ProjectPapers projectId={7} origin="uploads" visible={false} />)
  expect(screen.queryByRole('progressbar')).toBeNull()
  await act(async () => uploads[0].resolve(Response.json({ message: 'Arquivo ilegível.' }, { status: 400 })))
  rerender(<ProjectPapers projectId={7} origin="uploads" />)
  expect(form.getByRole('progressbar')).toBe(progress)
  expect(progress.value).toBe(1)
  expect(form.getByText('Enviando e analisando b.txt')).toBeTruthy()
  expect((uploads[1].data.get('file') as File).name).toBe('b.txt')
  expect(uploads[1].data.get('year')).toBe('2025')
  expect(uploads[1].data.get('phase')).toBe('Discursiva')

  const saved = { ...report, total: 1, classified: 1, papers: [{
    id: 42, title: 'Prova B', phase: 'Discursiva', year: 2025,
    format: 'txt', source_url: null, questions: [{
      label: '1', page: 1, statement: 'Calcule a área.', subject: 'Matemática', topic: 'Geometria plana',
    }],
  }] }
  await act(async () => uploads[1].resolve(Response.json(saved)))
  expect(progress.value).toBe(2)
  expect(form.getByText('1 prova analisada. 1 arquivo com erro.')).toBeTruthy()
  expect(form.getByText('Arquivo ilegível.')).toBeTruthy()
  expect(screen.getByRole('heading', { name: 'Prova B' })).toBeTruthy()
  expect(screen.getByText('2025 · Discursiva · 1 questão')).toBeTruthy()

  fireEvent.click(form.getByRole('button', { name: 'Tentar novamente' }))
  expect(uploads).toHaveLength(3)
  expect((uploads[2].data.get('file') as File).name).toBe('a.txt')
  await act(async () => uploads[2].resolve(Response.json(saved)))
  expect(form.queryByText('Arquivo ilegível.')).toBeNull()
  expect(form.getAllByText('Analisado')).toHaveLength(2)
})

it('recusa só os arquivos inválidos e mantém os que cabem no limite', async () => {
  const fetch = vi.fn(() => Promise.resolve(Response.json(report)))
  vi.stubGlobal('fetch', fetch)
  render(<ProjectPapers projectId={7} origin="uploads" />)
  const form = within(screen.getByRole('region', { name: 'Adicionar provas' }))
  fireEvent.change(form.getByLabelText('Arquivos das provas'), {
    target: { files: [
      new File(['Prova'], 'prova.txt'),
      new File([new Uint8Array(12 * 1024 * 1024 + 1)], 'grande.pdf'),
      new File(['Prova'], 'invalido.csv'),
    ] },
  })
  expect(form.getByRole('alert').textContent).toMatch(/grande.pdf.*12 MB.*invalido.csv.*PDF ou TXT/)
  expect(form.getByText('prova.txt')).toBeTruthy()
  expect(form.queryByRole('button', { name: 'Remover grande.pdf' })).toBeNull()
  fireEvent.click(form.getByRole('button', { name: 'Remover prova.txt' }))
  expect(form.getByRole<HTMLButtonElement>('button', { name: 'Enviar e analisar' }).disabled).toBe(true)
  await waitFor(() => expect(fetch).toHaveBeenCalledTimes(1))
})

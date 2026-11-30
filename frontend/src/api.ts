import { useEffect, useState } from 'react'

export interface Exam {
  slug: string
  name: string
  institution: string
  board: string
  archive_url: string
  note: string
}

export interface Project {
  id: number
  name: string
  exam_slug: string | null
}

export interface PaperReport {
  papers: {
    id: number
    title: string
    year: number
    phase: string
    format: string
    source_url: string | null
    questions: {
      label: string
      page: number
      statement: string
      subject: string | null
      topic: string | null
    }[]
  }[]
  phases: string[]
  subjects: string[]
  total: number
  classified: number
  topics: {
    subject: string; topic: string; count: number; subject_total: number; years: number[]
    trend: Trend; priority: Priority
  }[]
}

export interface OfficialCandidate {
  url: string
  title: string
  year: number | null
  phase: string | null
  catalogued: boolean
  matching_questions: number
}

export interface OfficialSearch {
  online: boolean
  results: OfficialCandidate[]
}

export interface RecentPull {
  added: number
  duplicated: number
  failed: string[]
}

export interface Paper {
  code: string
  year: number
  edition: string
  phase: string
  title: string
  source_url: string
  answer_url: string | null
  expected: number
  question_count: number
}

export type Trend = 'todos' | 'recente' | 'sumiu' | 'intermitente' | 'insuficiente'
export type Priority = 'primeiro' | 'reforco' | 'depois'

export interface Topic {
  subject: string
  name: string
  count: number
  total: number
  percentage: number
  years: number[]
  trend: Trend
  priority: Priority
}

export interface Study {
  exam: Exam
  papers: Paper[]
  phases: string[]
  subjects: string[]
  years: number[]
  total: number
  expected: number
  classified: number
  topics: Topic[]
}

export interface Question {
  paper: Paper
  number: number
  label: string | null
  page: number
  subject: string
  topic: string | null
  statement: string
  answer: string | null
  answer_url: string | null
}

export async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch('/api' + path, init)
  if (!response.ok) {
    const result = await response.json().catch(() => null)
    throw new Error(result?.message ?? 'Não foi possível consultar o catálogo.')
  }
  return response.json() as Promise<T>
}

export function sendJson<T>(path: string, method: 'POST' | 'PATCH', data: unknown): Promise<T> {
  return request(path, { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) })
}

export function examPath(slug: string, endpoint: string, filters: Record<string, string>) {
  const query = new URLSearchParams(Object.entries(filters).filter(([, value]) => value))
  return '/exams/' + encodeURIComponent(slug) + '/' + endpoint + '?' + query
}

export function useRequest<T>(url: string | null) {
  const [result, setResult] = useState<{ url: string; data?: T; error?: string }>()
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    if (!url) return
    const controller = new AbortController()
    request<T>(url, { signal: controller.signal })
      .then(data => setResult({ url, data }))
      .catch(error => { if (!controller.signal.aborted) setResult({ url, error: error.message }) })
    return () => controller.abort()
  }, [url, attempt])
  const current = result?.url === url ? result : undefined
  return { ...current, retry: () => { setResult(undefined); setAttempt(previous => previous + 1) } }
}

// @vitest-environment jsdom

import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'

function rgb(color) {
  return color.startsWith('#')
    ? color.slice(1).match(/.{2}/g).map(channel => Number.parseInt(channel, 16))
    : (color.match(/\d+/g) ?? []).map(Number)
}

function contrast(first, second) {
  const luminance = hex => rgb(hex).reduce((total, channel, index) => {
    const value = channel / 255
    const linear = value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
    return total + linear * [0.2126, 0.7152, 0.0722][index]
  }, 0)
  const values = [luminance(first), luminance(second)]
  return (Math.max(...values) + 0.05) / (Math.min(...values) + 0.05)
}

it('mantém as superfícies do tema escuro próximas do cinza e o texto legível', () => {
  const style = document.createElement('style')
  style.textContent = readFileSync('src/styles.css', 'utf8').replace(/^@import[^\n]*\n/, '')
  document.head.append(style)
  try {
    const rules = [...style.sheet.cssRules]
    const rule = selector => rules.find(item => item.selectorText === selector)
    const light = rule(':root').style
    const darkRule = rules.find(item => item.selectorText?.includes('data-theme') && item.selectorText.includes('dark'))
    const dark = darkRule.style
    const token = name => dark.getPropertyValue(name).trim()

    const backgroundToken = name => name ? token(name) : dark.background
    for (const name of ['', '--surface', '--sidebar', '--sidebar-active', '--table-head', '--coverage-bg', '--chip']) {
      const channels = rgb(backgroundToken(name))
      expect(Math.max(...channels) - Math.min(...channels), name || 'fundo da página').toBeLessThanOrEqual(12)
    }
    for (const [text, surface] of [
      ['--text', '--surface'], ['--muted', '--surface'], ['--sidebar-text', '--sidebar'],
      ['--field-text', '--table-head'], ['--coverage-text', '--coverage-bg'],
      ['--action-ink', '--action-bg'], ['--action-ink', '--action-hover'],
    ]) {
      expect(contrast(token(text), token(surface)), text + ' em ' + surface).toBeGreaterThanOrEqual(4.5)
    }

    const background = rule('.tooltip').style.background
    const resolve = theme => {
      const variable = background.match(/^var\((--[\w-]+)\)$/)
      return variable ? theme.getPropertyValue(variable[1]).trim() : background
    }
    expect(resolve(light)).toBe('#26352e')
    expect(resolve(dark)).toBe(token('--sidebar'))
    const sample = document.createElement('div')
    document.body.append(sample)
    try {
      sample.style.background = rule('.dialog::backdrop').style.background
      expect(getComputedStyle(sample).backgroundColor).toBe('rgba(10, 20, 14, 0.6)')
      sample.style.background = rule(darkRule.selectorText + ' .dialog::backdrop').style.background
      expect(getComputedStyle(sample).backgroundColor).toBe('rgba(8, 9, 12, 0.7)')
    } finally {
      sample.remove()
    }
  } finally {
    style.remove()
  }
})

it('usa a paleta Floresta ao focar campos e selecionar opções', () => {
  const css = readFileSync('src/styles.css', 'utf8')
  expect(css).toMatch(/:focus-visible\s*\{\s*outline:\s*3px solid var\(--focus-ring\)/)
  expect(css).toMatch(/select:focus\s*\{\s*border-color:\s*var\(--focus-ring\)/)
  expect(css).toMatch(/option:is\(:hover, :focus-visible, :checked\)\s*\{\s*background:\s*var\(--accent-soft\)/)
  expect(css).not.toMatch(/#(?:9276ee|8869cd|efe7ff|573899|211b3e06)\b/i)
})

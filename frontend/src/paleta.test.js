// @vitest-environment jsdom

import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'

it('mantém dicas e fundo das janelas na paleta Floresta em ambos os temas', () => {
  const style = document.createElement('style')
  style.textContent = readFileSync('src/styles.css', 'utf8').replace(/^@import[^\n]*\n/, '')
  document.head.append(style)
  try {
    const rules = [...style.sheet.cssRules]
    const rule = selector => rules.find(item => item.selectorText === selector)
    const light = rule(':root').style
    const dark = rules.find(item => item.selectorText?.includes('data-theme') && item.selectorText.includes('dark')).style
    const background = rule('.tooltip').style.background
    const resolve = theme => {
      const variable = background.match(/^var\((--[\w-]+)\)$/)
      return variable ? theme.getPropertyValue(variable[1]).trim() : background
    }
    expect(resolve(light)).toBe('#26352e')
    expect(resolve(dark)).toBe('#192820')
    const sample = document.createElement('div')
    sample.style.background = rule('.dialog::backdrop').style.background
    document.body.append(sample)
    expect(getComputedStyle(sample).backgroundColor).toBe('rgba(10, 20, 14, 0.6)')
    sample.remove()
  } finally {
    style.remove()
  }
})

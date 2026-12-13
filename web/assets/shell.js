const $ = (s, root = document) => root.querySelector(s)
const $$ = (s, root = document) => [...root.querySelectorAll(s)]
const esc = (v) =>
  String(v ?? '').replace(
    /[&<>"']/g,
    (c) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[
        c
      ]
  )
const enc = encodeURIComponent
const icon = (n) => `<span class="ms" aria-hidden="true">${n}</span>`
const action = (name, glyph, attrs = '') =>
  `<button type="button" class="icon" aria-label="${esc(name)}" data-tip="${esc(name)}" ${attrs}>${icon(glyph)}</button>`
const brand = `<a class="brand" href="/"><img class="brand-mark" src="/assets/pitchseal-mark.png" alt="" width="30" height="30" decoding="async">PitchSeal</a>`
const money = (n, c = 'USD') =>
  new Intl.NumberFormat(undefined, {
    style: 'currency',
    currency: /^[A-Z]{3}$/.test(c) ? c : 'USD',
    maximumFractionDigits: 2
  }).format(Number(n) || 0)
const pretty = (s) =>
  String(s ?? '')
    .replaceAll('_', ' ')
    .replace(/^./, (c) => c.toUpperCase())
const safeUrl = (v) => {
  try {
    const u = new URL(v)
    return ['https:', 'http:'].includes(u.protocol) ? esc(u.href) : ''
  } catch {
    return ''
  }
}
const badge = (s) =>
  `<span class="status" data-status="${esc(String(s).toLowerCase())}">${esc(pretty(s))}</span>`
const spin = '<span class="ms spin" aria-hidden="true">progress_activity</span>' 
const main = $('main')
const page = document.body.dataset.page
const parts = location.pathname.split('/').filter(Boolean)
const id = enc(parts[2] || '')
let toastTimer
function toast(message) {
  const el = $('#ps-toast')
  announce(message)
  el.textContent = message
  el.hidden = false
  clearTimeout(toastTimer)
  toastTimer = setTimeout(() => (el.hidden = true), 4500)
}
async function api(path, method = 'GET', body) {
  const res = await fetch(path, {
    method,
    credentials: 'same-origin',
    headers: {
      Accept: 'application/json',
      ...(body ? { 'Content-Type': 'application/json' } : {})
    },
    body: body ? JSON.stringify(body) : undefined
  })
  if (res.status === 204) return {}
  let data
  try {
    data = await res.json()
  } catch {
    throw Error('The PitchSeal API is unavailable. Please retry.')
  }
  if (!res.ok)
    throw Error(
      data.error?.message ||
        data.message ||
        data.error ||
        `Request failed (${res.status})`
    )
  return data
}
async function busy(button, fn) {
  if (button?.disabled) return
  const saved = button?.innerHTML
  if (button) {
    button.disabled = true
    button.innerHTML = spin
  }
  try {
    return await fn()
  } catch (e) {
    const dialog = button?.closest('dialog')
    if (dialog) {
      let error = $('[data-error]', dialog)
      if (!error) {
        error = document.createElement('p')
        error.dataset.error = ''
        error.setAttribute('role', 'alert')
        dialog.append(error)
      }
      error.textContent = e.message
    } else toast(e.message)
  } finally {
    if (button) {
      button.disabled = false
      button.innerHTML = saved
    }
  }
}
function fail(el, e, retry) {
  el.innerHTML = `<div class="empty"><h3>Couldn’t load this view</h3><p>${esc(e.message)}</p><button>Try again</button></div>`
  $('button', el).onclick = retry
}
function modal(title, html, drawer = false) {
  const d = document.createElement('dialog')
  d.setAttribute('closedby', 'any')
  d.setAttribute('aria-label', title)
  d.className = drawer ? 'drawer' : ''
  d.innerHTML = `<div class="row between"><h2>${esc(title)}</h2>${action('Close', 'close', 'data-close')}</div>${html}`
  document.body.append(d)
  $('[data-close]', d).onclick = () => d.close()
  const opener = document.activeElement
  d.addEventListener('close', () => {
    d.remove()
    if (opener?.isConnected) opener.focus({preventScroll:true})
    announce(title + ' closed')
  }, { once: true })
  announce(title + ' opened')
  d.showModal()
  return d
}
function field(
  name,
  value = '',
  type = 'text',
  label = pretty(name),
  required = false
) {
  let attr = `name="${esc(name)}" ${required ? 'required' : ''}`
  return `<label>${esc(label)}${type === 'area' ? `<textarea ${attr}>${esc(value)}</textarea>` : `<input ${attr} type="${type === 'decimal' ? 'text' : type}" ${type === 'decimal' ? 'inputmode="decimal" pattern="[0-9]+([.][0-9]+)?"' : ''} value="${esc(value)}">`}</label>`
}
function choice(name, options, current, label = pretty(name)) {
  return `<fieldset><legend>${esc(label)}</legend><div class="segments">${options.map((o) => `<label><input type="radio" name="${name}" value="${esc(o)}" ${o === current ? 'checked' : ''}><span>${esc(pretty(o))}</span></label>`).join('')}</div></fieldset>`
}
function dropdown(name, options, current, label = pretty(name)) {
  const key = 'options-' + name
  return `<div class="dropdown"><label id="${key}-label">${esc(label)}</label><input type="hidden" name="${name}" value="${esc(current)}"><button type="button" aria-labelledby="${key}-label ${key}-value" aria-haspopup="listbox" aria-expanded="false" popovertarget="${key}"><span id="${key}-value">${esc(current)}</span>${icon('arrow_downward')}</button><div class="options" id="${key}" role="listbox" aria-labelledby="${key}-label" popover>${options.map((v) => `<button type="button" role="option" aria-selected="${v === current}" data-option="${esc(v)}">${esc(pretty(v))}</button>`).join('')}</div></div>`
}
function toggle(name, label, on = false) {
  return `<label class="check"><input type="checkbox" name="${name}" ${on ? 'checked' : ''}><span>${esc(label)}</span></label>`
}
function dataForm(form) {
  return Object.fromEntries(new FormData(form))
}
function table(head, rows) {
  return rows.length
    ? `<table><thead><tr>${head.map((x) => `<th>${esc(x)}</th>`).join('')}</tr></thead><tbody>${rows.map((r) => `<tr>${r.map((v, i) => `<td data-label="${esc(head[i])}">${v}</td>`).join('')}</tr>`).join('')}</tbody></table>`
    : '<p class="empty">No records to show.</p>'
}
function bars(items, key, val, format = String) {
  const max = Math.max(1, ...items.map((x) => Number(x[val]) || 0))
  return items.length
    ? items
        .map(
          (x) =>
            `<div class="bar"><div class="row between"><span>${esc(pretty(x[key]))}</span><b>${esc(format(x[val]))}</b></div><div><i style="width:${Math.max(0, (100 * x[val]) / max)}%"></i></div></div>`
        )
        .join('')
    : '<p>No activity yet.</p>'
}
function recordList(rows) {
  if (!rows?.length) return '<p>No activity yet.</p>'
  return rows
    .map((row) => {
      if (row.event_type || row.author_name || row.session_id) {
        const title =
          row.author_name || pretty(row.event_type || 'Viewer session')
        const context = [
          row.proposal_title,
          row.section_title,
          row.viewer_name || row.viewer_email,
          row.duration_seconds ? row.duration_seconds + ' s' : ''
        ]
          .filter(Boolean)
          .map((item) => '<span>' + esc(item) + '</span>').join('')
        const date = row.created_at
          ? new Date(row.created_at).toLocaleString()
          : ''
        return `<article class="deal-event">${icon(row.author_name ? 'chat' : row.event_type === 'signed' ? 'draw' : 'visibility')}<div><strong>${esc(title)}</strong><p class="meta-items">${esc(row.body) || context || esc(row.session_id)}</p><small>${esc(date || row.viewer_email)}</small></div></article>`
      }
      return `<dl class="detail-grid">${Object.entries(row)
        .filter(([, v]) => v != null && v !== '' && typeof v !== 'object')
        .map(
          ([k, v]) =>
            `<div class="${k === 'content_sha256' ? 'wide mono' : ''}"><dt>${k === 'content_sha256' ? 'Content hash (SHA-256)' : esc(pretty(k))}</dt><dd>${esc(v)}</dd></div>`
        )
        .join('')}</dl>`
    })
    .join('')
}
function certificate(s) {
  if (!s) return ''
  const details = {
    certificate_id: s.certificate_id,
    signer_name: s.signer_name,
    signer_email: s.signer_email,
    signer_title: s.signer_title,
    signed_at: s.signed_at,
    signer_ip: s.signer_ip,
    user_agent: s.user_agent,
    content_sha256: s.content_sha256
  }
  const ink =
    s.signature_type === 'drawn' &&
    /^data:image[/]png;base64,[A-Za-z0-9+/=]+$/.test(s.signature_data)
      ? `<img width="320" height="100" src="${esc(s.signature_data)}" alt="Signature of ${esc(s.signer_name)}">`
      : `<div class="sig">${esc(s.signature_type === 'typed' ? s.signature_data : s.signer_name)}</div>`
  return `<section class="certificate"><h2>Verification certificate</h2>${ink}${recordList([details])}<button data-print>${icon('print')} Print signed copy</button></section>`
}
const navGroups = [
  [
    'Workspace',
    [
      ['dashboard', 'Dashboard', 'dashboard'],
      ['proposals', 'Proposals', 'description']
    ]
  ],
  [
    'Library',
    [
      ['templates', 'Templates', 'grid_view'],
      ['catalog', 'Service catalog', 'inventory_2'],
      ['snippets', 'Content snippets', 'article'],
      ['clients', 'Clients', 'group']
    ]
  ],
  [
    'Insights & settings',
    [
      ['analytics', 'Analytics', 'bar_chart'],
      ['settings', 'Brand & payments', 'tune'],
      ['developers', 'API & MCP', 'code']
    ]
  ]
]
const nav = navGroups
  .map(
    ([title, links]) =>
      `<section><strong>${title}</strong>${links.map(([url, label, g]) => `<a href="/app/${url}" ${page === url ? 'aria-current="page"' : ''}>${icon(g)}${label}</a>`).join('')}</section>`
  )
  .join('')
const themeButton = () =>
  action(
    'Switch color theme',
    document.documentElement.dataset.surface === 'dark'
      ? 'light_mode'
      : 'dark_mode',
    'data-theme'
  )
$$('[data-theme]').forEach(
  (b) =>
    (b.innerHTML = icon(
      document.documentElement.dataset.surface === 'dark'
        ? 'light_mode'
        : 'dark_mode'
    ))
)
if (page === 'proposal-edit' || page === 'proposal-analytics') {
  const active =
    '/app/proposals'
  $$('#side nav a').forEach((link) => {
    if (link.pathname === active) link.setAttribute('aria-current', 'page')
  })
}
document.addEventListener('click', (e) => {
  if (e.target.closest('[data-theme]')) {
    const dark = document.documentElement.dataset.surface !== 'dark'
    document.documentElement.dataset.surface = dark ? 'dark' : 'light'
    localStorage.setItem('ps-surface', dark ? 'dark' : 'light')
    $$('[data-theme]').forEach(
      (b) => (b.innerHTML = icon(dark ? 'light_mode' : 'dark_mode'))
    )
  }
  if (e.target.closest('[data-menu]'))
    modal('Navigation', `<nav aria-label="Workspace navigation">${nav}</nav>`, true)
  if (e.target.closest('[data-print]')) window.print()
})
document.addEventListener(
  'beforetoggle',
  (e) => {
    const list = e.target
    if (!list.matches('.options') || e.newState !== 'open') return
    const b = list.previousElementSibling,
      r = b.getBoundingClientRect(),
      height = Math.min(260, list.childElementCount * 42)
    list.style.left = Math.max(8, Math.min(innerWidth - 190, r.left)) + 'px'
    list.style.top =
      (r.bottom + height + 8 < innerHeight
        ? r.bottom + 4
        : Math.max(8, r.top - height - 4)) + 'px'
  },
  true
)
document.addEventListener(
  'toggle',
  (e) => {
    if (!e.target.matches('.options')) return
    const open = e.newState === 'open'
    e.target.previousElementSibling.setAttribute('aria-expanded', open)
    if (open && !e.target.contains(document.activeElement))
      (
        e.target.querySelector('[aria-selected=true]') ||
        e.target.firstElementChild
      )?.focus()
  },
  true
)
document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-option]')
  if (!b) return
  const list = b.parentNode,
    root = list.parentNode,
    input = $('input', root)
  input.value = b.dataset.option
  list.previousElementSibling.firstElementChild.textContent = input.value
  $$('[role=option]', list).forEach((o) =>
    o.setAttribute('aria-selected', o === b)
  )
  list.hidePopover()
  list.previousElementSibling.focus()
  input.dispatchEvent(new Event('input', { bubbles: true }))
})
document.addEventListener('keydown', (e) => {
  const options = e.target.closest('.options')
  if (!options || !['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key))
    return
  e.preventDefault()
  const buttons = $$('button', options),
    i = buttons.indexOf(e.target)
  buttons[
    e.key === 'Home'
      ? 0
      : e.key === 'End'
        ? buttons.length - 1
        : (i + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) %
          buttons.length
  ].focus()
})

const tip = document.createElement('div')
tip.className = 'tip'
tip.hidden = true
document.body.append(tip)
function showTip(e) {
  const b = e.target.closest('[data-tip]')
  if (!b) return
  tip.textContent = b.dataset.tip
  tip.hidden = false
  const r = b.getBoundingClientRect()
  tip.style.left =
    Math.max(6, Math.min(innerWidth - tip.offsetWidth - 6, r.left)) + 'px'
  tip.style.top =
    (r.top > 38 ? r.top - tip.offsetHeight - 5 : r.bottom + 5) + 'px'
}
for (const ev of ['pointerover', 'focusin'])
  document.addEventListener(ev, showTip)
for (const ev of ['pointerout', 'focusout', 'click', 'scroll'])
  document.addEventListener(ev, () => (tip.hidden = true), true)
function announce(message) {
  $('#ps-live').textContent = message
}
function bindDrag(root, source, target, drop) {
  let origin, hover
  function clear() {
    origin?.classList.remove('drag-source')
    hover?.classList.remove('drop-target')
    origin = hover = null
  }
  root.addEventListener('dragstart', e => {
    origin = e.target.closest(source)
    if (!origin) return
    e.dataTransfer.effectAllowed = 'move'
    e.dataTransfer.setData('text/plain', origin.textContent.trim())
    origin.classList.add('drag-source')
  })
  root.addEventListener('dragover', e => {
    const next = e.target.closest(target)
    if (!origin || !next || next === origin) return
    e.preventDefault()
    hover?.classList.remove('drop-target')
    hover = next
    hover.classList.add('drop-target')
  })
  root.addEventListener('dragleave', e => {
    if (hover && !hover.contains(e.relatedTarget)) hover.classList.remove('drop-target')
  })
  root.addEventListener('drop', e => {
    const from = origin, to = e.target.closest(target)
    clear()
    if (!from || !to || from === to) return
    e.preventDefault()
    drop(from, to)
  })
  root.addEventListener('dragend', clear)
}
function tabs(label, entries, current) {
  return `<div class="tab-strip" role="tablist" aria-label="${esc(label)}">${entries.map(([key, name, panel]) => `<button type="button" role="tab" id="tab-${key}" aria-controls="${panel}" aria-selected="${current === key}" tabindex="${current === key ? 0 : -1}">${name}</button>`).join('')}</div>`
}
function selectTab(button) {
  for (const tab of $$('[role=tab]', button.parentElement)) {
    tab.setAttribute('aria-selected', tab === button)
    tab.tabIndex = tab === button ? 0 : -1
  }
}
async function allProposals(params = {}) {
  const items = []
  for (let page = 1; ; page++) {
    const data = await api('/api/proposals?' + new URLSearchParams({...params, page, per_page:100}))
    items.push(...data.items)
    if (page >= data.total_pages || !data.items.length) return items
  }
}
function openJump() {
  const entries = navGroups.flatMap(([, links]) => links.map(([path, label]) => ({label, url:'/app/' + path})))
  entries.push({label:'New proposal', url:'/app/proposals/new'}, {label:'Toggle theme'}, {label:'Keyboard shortcuts', shortcuts:true})
  const d = modal('Quick jump', '<input type="search" aria-label="Search pages and proposals" role="combobox" aria-expanded="true" aria-autocomplete="list" aria-controls="jump-list" placeholder="Search pages and proposals"><div role="listbox" aria-label="Results" id="jump-list"></div><p data-empty hidden>No matches</p>')
  const input = $('input', d), list = $('#jump-list', d)
  let matches, index = 0
  function highlight() {
    const options = [...list.children]
    options.forEach((o,i) => o.setAttribute('aria-selected', i === index))
    if (options[index]) {
      input.setAttribute('aria-activedescendant', options[index].id)
      options[index].scrollIntoView({block:'nearest'})
    } else input.removeAttribute('aria-activedescendant')
  }
  function filter() {
    matches = entries.filter(x => x.label.toLowerCase().includes(input.value.trim().toLowerCase()))
    index = 0
    list.innerHTML = matches.map((x,i) => `<div class="jump-option" role="option" data-index="${i}" id="jump-${i}">${esc(x.label)}</div>`).join('')
    $('[data-empty]', d).hidden = !!matches.length
    highlight()
  }
  function run(i) {
    const item = matches[i]
    if (!item) return
    d.close()
    if (item.url) location.assign(item.url)
    else if (item.shortcuts) d.addEventListener('close',openShortcuts,{once:true})
    else $('[data-theme]')?.click()
  }
  input.oninput = filter
  input.onkeydown = e => {
    if (e.key === 'Escape') { e.preventDefault(); d.close(); return }
    if (e.key === 'Enter') { e.preventDefault(); run(index) }
    if (!matches.length || !['ArrowDown','ArrowUp'].includes(e.key)) return
    e.preventDefault()
    index = (index + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length
    highlight()
  }
  list.onclick = e => {
    const item = e.target.closest('[role=option]')
    if (item) run(Number(item.dataset.index))
  }
  input.focus()
  filter()
  allProposals().then(items => {
    if (!d.open) return
    entries.push(...items.map(p => ({label:p.title, url:'/app/proposals/' + enc(p.id) + '/edit'})))
    filter()
  }).catch(e => { if (d.open) $('[data-empty]', d).after(document.createTextNode(e.message)) })
}
document.addEventListener('click', e => {
  if (e.target.closest('[data-jump]')) openJump()
})
document.addEventListener('keydown', e => {
  const trigger = e.target.closest('.dropdown > button')
  if (trigger && ['ArrowUp','ArrowDown','Home','End'].includes(e.key)) {
    e.preventDefault()
    const options = trigger.nextElementSibling
    options.showPopover()
    const selected = options.querySelector('[aria-selected=true]') || options.firstElementChild
    const next = e.key === 'End' ? options.lastElementChild : e.key === 'Home' ? options.firstElementChild : selected
    next?.focus()
    return
  }
  const option = e.target.closest('.options')
  if (option && e.key === 'Escape') {
    e.preventDefault()
    option.hidePopover()
    option.previousElementSibling.focus()
    return
  }
  const tab = e.target.closest('[role=tab]')
  if (tab && ['ArrowLeft','ArrowRight','Home','End'].includes(e.key)) {
    e.preventDefault()
    const list = [...tab.parentNode.children]
    const i = e.key === 'Home' ? 0 : e.key === 'End' ? list.length - 1 : (list.indexOf(tab) + (e.key === 'ArrowRight' ? 1 : -1) + list.length) % list.length
    list[i].focus()
    list[i].click()
  }
  if (document.querySelector('dialog[open]')) return
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && $('#top')) {
    e.preventDefault()
    openJump()
  }
  if (e.key === '?' && localStorage.getItem('ps-question-shortcut') !== 'off' && !e.target.closest('input,textarea,select,[contenteditable=true]')) {
    e.preventDefault()
    openShortcuts()
  }
})
function chapterMarkup(body) {
  const html = []
  let list = false
  for (const line of body.split('\n')) {
    const check = /^- \[[ xX]\] /.test(line)
    if (list && !check) html.push('</ul>')
    if (!list && check) html.push('<ul class="scope">')
    list = check
    const format = value => esc(value).replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    if (check) html.push('<li>' + icon('check') + '<span>' + format(line.slice(6)) + '</span></li>')
    else if (line.startsWith('## ')) html.push('<h3>' + format(line.slice(3)) + '</h3>')
    else if (line.startsWith('> ')) html.push('<blockquote>' + format(line.slice(2)) + '</blockquote>')
    else if (line.trim()) html.push('<p>' + format(line) + '</p>')
  }
  if (list) html.push('</ul>')
  return html.join('')
}

function narrative(s) {
  const lines = s.body
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean)
  if (/^(## |>|- \[)|\*\*/m.test(s.body)) return chapterMarkup(s.body)
  if (s.kind === 'scope')
    return `<ul class="scope">${lines.map((l) => `<li>${icon('check')}<span>${esc(l.replace(/^[-*]\s*/, ''))}</span></li>`).join('')}</ul>`
  if (s.kind === 'timeline')
    return `<div class="timeline">${lines
      .map((l) => {
        const pos = l.indexOf(':')
        return pos < 0
          ? `<p>${esc(l)}</p>`
          : `<div><b>${esc(l.slice(0, pos))}</b><span>${esc(l.slice(pos + 1).trim())}</span></div>`
      })
      .join('')}</div>`
  return chapterMarkup(s.body)
}

function openShortcuts() {
    const shortcuts = modal('Keyboard shortcuts', '<dl class="keys"><dt>Ctrl / Cmd + K</dt><dd>Quick jump in the workspace</dd><dt>Ctrl / Cmd + S</dt><dd>Save in the proposal builder</dd><dt>Alt + ArrowUp / ArrowDown</dt><dd>Move a chapter or pricing item</dd><dt>Escape</dt><dd>Close a menu or dialog</dd><dt>?</dt><dd>Show shortcuts</dd></dl>' + toggle('shortcut_enabled','Enable the ? shortcut',localStorage.getItem('ps-question-shortcut') !== 'off'))
    $('input',shortcuts).onchange = event => localStorage.setItem('ps-question-shortcut', event.target.checked ? 'on' : 'off')
}

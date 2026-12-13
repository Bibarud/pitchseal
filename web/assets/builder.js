const view = $('#view'),
  isNew = parts.at(-1) === 'new'
const palette = {
  emerald: '#0f766e',
  indigo: '#4338ca',
  amber: '#a1660d',
  rose: '#ad4766',
  slate: '#536374'
}
let draft,
  clients,
  active = 0,
  saving = false
const chapter = (title = 'New chapter', body = '', locked = false) => ({
  id: crypto.randomUUID(),
  title,
  body,
  locked,
  position: 0,
  kind: 'text'
})
function newLine(extra = {}) {
  return {
    id: crypto.randomUUID(),
    name: 'New service',
    description: '',
    unit_price: 0,
    quantity: 1,
    billing_cycle: 'one_time',
    optional: false,
    selected: true,
    editable_qty: false,
    tier_group: null,
    sku: null,
    ...extra
  }
}
async function startBuilder() {
  try {
    const [people, s, p] = await Promise.all([
      api('/api/clients'),
      api('/api/settings'),
      isNew ? null : api('/api/proposals/' + id)
    ])
    clients = people.items
    draft = p || {
      title: 'Untitled proposal',
      client_id: null,
      client_name: '',
      client_email: '',
      client_company: '',
      currency: s.default_currency,
      accent_theme: s.accent_theme,
      valid_until: '',
      passcode: '',
      require_viewer_identity: false,
      pricing_mode: 'table',
      discount_percent: 0,
      tax_percent: 0,
      deposit_percent: 30,
      onboarding_enabled: true,
      booking_url: s.booking_url,
      terms_markdown: '',
      cover_subtitle: '',
      sections: [chapter('Overview')],
      pricing_items: []
    }
    if (isNew) setClient(new URLSearchParams(location.search).get('client_id'))
    render()
  } catch (e) {
    fail(view, e, startBuilder)
  }
}
function setClient(value) {
  const c = clients.find((x) => x.id === value)
  if (c)
    Object.assign(draft, {
      client_id: c.id,
      client_name: c.name,
      client_email: c.email,
      client_company: c.company
    })
}
const grip = '<span class="grip" aria-hidden="true">' + icon("drag_indicator") + "</span>"
function sectionRail() {
  return draft.sections
    .map(
      (s, i) =>
        `<div class="record" role="group" draggable="true" tabindex="0" aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown" data-chapter="${i}" aria-label="Chapter ${esc(s.title)}">${grip}<button type="button" data-section="${i}" class="${active === i ? 'selected' : ''}">${esc(s.title || 'Untitled chapter')}</button><div class="chapter-controls" data-index="${i}">${action('Move up', 'arrow_upward', `data-move="-1" ${i === 0 ? 'disabled' : ''}`)}${action('Move down', 'arrow_downward', `data-move="1" ${i === draft.sections.length - 1 ? 'disabled' : ''}`)}${action(s.locked ? 'Unlock chapter' : 'Lock chapter', s.locked ? 'lock' : 'lock_open', 'data-lock')}${action('Remove chapter', 'delete', `data-remove ${s.locked ? 'disabled' : ''}`)}</div></div>`
    )
    .join('')
}
function priceEditor(item, i) {
  return `<div class="record stack" role="group" draggable="true" tabindex="0" aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown" aria-label="Pricing item ${esc(item.name)}" data-line="${i}"><div class="row between">${grip}<b>Item ${i + 1}</b><div class="row">${action("Move item up","arrow_upward",`data-line-move="-1" ${i === 0 ? "disabled" : ""}`)}${action("Move item down","arrow_downward",`data-line-move="1" ${i === draft.pricing_items.length - 1 ? "disabled" : ""}`)}${action('Remove item', 'delete', 'data-delete-line')}</div></div>${field('name', item.name, 'text', 'Service or package', true)}${field('description', item.description, 'area')}${field('sku', item.sku)}<div class="split">${field('unit_price', item.unit_price, 'decimal')}${field('quantity', item.quantity, 'decimal')}</div>${choice('cycle' + i, ['one_time', 'monthly'], item.billing_cycle, 'Billing cycle')}${toggle('optional', 'Optional add-on', item.optional)}${toggle('selected', 'Selected by default', item.selected)}${toggle('editable_qty', 'Allow quantity changes', item.editable_qty)}${draft.pricing_mode === 'tiers' ? toggle('package', 'Selectable tier', !!item.tier_group) : ''}</div>`
}
function render() {
  const s = draft.sections[active]
  view.innerHTML = `<form id="builder" class="builder"><aside class="panel" aria-label="Chapter order"><h2>Chapters</h2><div id="rail">${sectionRail()}</div><div class="stack"><button type="button" data-add-chapter>Add chapter</button><button type="button" data-insert="snippets">Insert snippet</button><button type="button" data-insert="catalog">Insert service</button></div></aside><div class="stack"><section class="panel stack details"><h2>Proposal details</h2>${field('title', draft.title, 'text', 'Proposal title', true)}${field('cover_subtitle', draft.cover_subtitle, 'text', 'Cover subtitle')}<button type="button" data-client>${icon('group')} ${esc(draft.client_company || 'Choose a client')}</button>${field('client_name', draft.client_name)}${field('client_email', draft.client_email, 'email')}${field('client_company', draft.client_company)}${dropdown('currency', [...new Set([draft.currency, 'USD', 'EUR', 'GBP', 'INR', 'AUD', 'CAD'])], draft.currency)}${field('valid_until', draft.valid_until?.slice(0, 10), 'date', 'Valid until')}</section>${s ? `<section class="panel stack" data-content><h2>${esc(s.title)}</h2><fieldset class="stack" ${s.locked ? 'disabled' : ''}>${field('title', s.title, 'text', 'Chapter title', true)}</fieldset>${tabs('Chapter editor', [['write','Write','write-panel'],['preview','Preview','preview-panel']], 'write')}<div role="tabpanel" aria-labelledby="tab-write" id="write-panel"><fieldset class="stack" ${s.locked ? 'disabled' : ''}><div role="group" aria-label="Format chapter" class="format-bar">${['Heading','Bold','Checklist','Quote'].map(label => `<button type="button" data-format="${label}">${label}</button>`).join('')}</div>${field('body', s.body, 'area', 'Chapter content')}</fieldset></div><div id="preview-panel" tabindex="0" role="tabpanel" aria-labelledby="tab-preview" hidden></div>${s.locked ? '<small>Unlock this chapter in the chapter rail to edit it.</small>' : ''}</section>` : ''}<section class="panel stack"><h2>Investment</h2>${choice('pricing_mode', ['table', 'tiers'], draft.pricing_mode, 'Pricing presentation')}<div class="stack" id="lines">${draft.pricing_items.map(priceEditor).join('')}</div><button type="button" data-add-line>Add pricing item</button>${['discount_percent', 'tax_percent', 'deposit_percent'].map((k) => field(k, draft[k], 'decimal')).join('')}<section id="investment-summary"><h3>Live investment summary</h3><dl class="summary-values"></dl></section></section><section class="panel">${field('terms_markdown', draft.terms_markdown, 'area', 'Terms and conditions')}</section></div><aside class="panel stack" aria-label="Proposal inspector"><h2>Inspector</h2><label>Proposal accent</label><div class="swatches">${Object.entries(
    palette
  )
    .map(
      ([name, color]) =>
        `<button type="button" aria-label="${name}" data-theme-color="${name}" aria-pressed="${name === draft.accent_theme}" style="background:${color}"></button>`
    )
    .join(
      ''
    )}</div>${field('passcode', draft.passcode, 'password', 'Access passcode')}${toggle('require_viewer_identity', 'Require viewer identity', draft.require_viewer_identity)}${toggle('onboarding_enabled', 'Enable onboarding', draft.onboarding_enabled)}${field('booking_url', draft.booking_url, 'url', 'Kickoff booking URL')}<button class="primary" value="save">Save changes</button><button value="sent">${icon('send')} Mark sent</button><button value="preview">${icon('visibility')} Preview</button></aside></form>`
  updateSummary(false)
}
view.oninput = (e) => {
  const n = e.target.name
  if (!n) return
  const el = e.target
  let value = el.type === 'checkbox' ? el.checked : el.value
  const row = el.closest('[data-line]')
  if (row) {
    const item = draft.pricing_items[Number(row.dataset.line)]
    if (n === 'package') item.tier_group = value ? 'packages' : null
    else if (n.startsWith('cycle')) item.billing_cycle = value
    else
      item[n] = ['unit_price', 'quantity'].includes(n) ? Number(value) : value
    if (item.tier_group && value && ['selected', 'package'].includes(n)) {
      draft.pricing_items
        .filter((other) => other.tier_group)
        .forEach((other) => (other.selected = other === item))
      for (const el of $$('[data-line] input[name=selected]')) el.checked = draft.pricing_items[Number(el.closest('[data-line]').dataset.line)].selected
    }
    updateSummary(true)
    return
  }
  if (el.closest('[data-content]')) {
    draft.sections[active][n] = value
    if (n === 'title') $(`[data-section="${active}"]`).textContent = value
    return
  }
  draft[n] = n.endsWith('_percent') ? Number(value) : value
  if (n === 'currency' || n.endsWith('_percent')) updateSummary(true)
  if (n === 'pricing_mode') {
    const packages = draft.pricing_items.filter((item) => !item.optional)
    for (const [index, item] of packages.entries()) {
      item.tier_group = value === 'tiers' ? 'packages' : null
      item.selected = value === 'table' || index === 0
    }
    render()
    $('[name=pricing_mode]:checked').focus()
    updateSummary(true)
  }
}
async function pick(b, type) {
  const records =
    type === 'clients' ? clients : (await api('/api/' + type)).items
  const d = modal(
    type === 'clients' ? 'Choose a client' : 'Insert from ' + type,
    `<div class="stack">${records.map((r, i) => `<button data-pick="${i}">${esc(r.title || r.name)}${r.company ? '<small>' + esc(r.company) + '</small>' : ''}</button>`).join('') || '<p>No entries yet.</p>'}</div>`
  )
  d.onclick = (e) => {
    const button = e.target.closest('[data-pick]')
    if (!button) return
    const r = records[Number(button.dataset.pick)]
    if (type === 'clients') setClient(r.id)
    else if (type === 'snippets') {
      draft.sections.push(chapter(r.title, r.body, r.locked_default))
      active = draft.sections.length - 1
    } else
      draft.pricing_items.push(
        newLine({
          name: r.name,
          description: r.description,
          sku: r.sku,
          unit_price: r.unit_price,
          billing_cycle: r.billing_cycle
        })
      )
    d.close()
    render()
  }
}
view.onclick = (e) => {
  const b = e.target.closest('button[type=button]')
  if (!b || saving) return
  const d = b.dataset,
    i = Number(b.closest('[data-index]')?.dataset.index)
  if ('insert' in d || 'client' in d) {
    busy(b, () => pick(b, d.insert || 'clients'))
    return
  }
  if (b.matches('[role=tab]')) {
    selectTab(b)
    const preview = b.id === 'tab-preview'
    $('#write-panel').hidden = preview
    $('#preview-panel').hidden = !preview
    $('#preview-panel').innerHTML = narrative(draft.sections[active])
    return
  }
  if ('format' in d) {
    const area = $('[data-content] textarea')
    const start = area.selectionStart, end = area.selectionEnd
    const selection = area.value.slice(start, end) || {Heading:'Heading', Bold:'Bold text', Checklist:'Checklist item', Quote:'Quote'}[d.format]
    const prefix = {Heading:'## ', Bold:'**', Checklist:'- [ ] ', Quote:'> '}[d.format]
    const newline = d.format !== 'Bold' && start && area.value[start-1] !== '\n' ? '\n' : ''
    const suffix = d.format === 'Bold' ? '**' : end < area.value.length && area.value[end] !== '\n' ? '\n' : ''
    area.setRangeText(newline + prefix + selection + suffix, start, end, 'end')
    area.setSelectionRange(start + newline.length + prefix.length, start + newline.length + prefix.length + selection.length)
    area.focus()
    area.dispatchEvent(new Event('input',{bubbles:true}))
    return
  }
  if ('section' in d) active = Number(d.section)
  else if ('addChapter' in d) {
    draft.sections.push(chapter())
    active = draft.sections.length - 1
  } else if ('move' in d) {
    return moveEditorRow(b.closest('[data-chapter]'), i + Number(d.move))
  } else if ('lineMove' in d) {
    const row = b.closest('[data-line]')
    return moveEditorRow(row, Number(row.dataset.line) + Number(d.lineMove))
  } else if ('lock' in d) draft.sections[i].locked = !draft.sections[i].locked
  else if ('remove' in d) {
    draft.sections.splice(i, 1)
    active = Math.max(0, Math.min(active, draft.sections.length - 1))
  } else if ('addLine' in d)
    draft.pricing_items.push(
      newLine({
        tier_group: draft.pricing_mode === 'tiers' ? 'packages' : null,
        selected:
          draft.pricing_mode !== 'tiers' ||
          !draft.pricing_items.some((item) => item.tier_group && item.selected)
      })
    )
  else if ('deleteLine' in d)
    draft.pricing_items.splice(Number(b.closest('[data-line]').dataset.line), 1)
  else if ('themeColor' in d) draft.accent_theme = d.themeColor
  else return
  render()
  if ('section' in d || 'addChapter' in d) $(`[data-section="${active}"]`)?.focus()
}
view.onsubmit = (e) => {
  e.preventDefault()
  if (saving) return
  const mode = e.submitter?.value || "save"
  if (
    draft.pricing_items.some(
      (x) => !Number.isInteger(x.quantity) || x.quantity < 1
    )
  ) {
    toast('Each quantity must be a positive whole number')
    return
  }
  saving = true
  busy(e.submitter, async () => {
    draft.sections.forEach((s, i) => (s.position = i))
    const p = await api(
      draft.id ? '/api/proposals/' + enc(draft.id) : '/api/proposals',
      draft.id ? 'PUT' : 'POST',
      { ...draft, valid_until: draft.valid_until || '' }
    )
    Object.assign(draft, {id:p.id, slug:p.slug, status:p.status})
    history.replaceState(null, '', '/app/proposals/' + enc(p.id) + '/edit')
    if (mode === 'sent')
      await api('/api/proposals/' + enc(p.id) + '/status', 'PATCH', {
        status: 'sent'
      })
    if (mode === 'preview') location.assign('/p/' + enc(p.slug))
    else {
      toast(mode === 'sent' ? 'Proposal marked sent' : 'Proposal saved')
      draft.status = mode === 'sent' ? 'sent' : p.status
    }
  }).finally(() => (saving = false))
}
startBuilder()
function updateSummary(speak) {
  const values = {one:0, monthly:0}
  for (const item of draft.pricing_items) {
    if (item.selected) values[item.billing_cycle === 'monthly' ? 'monthly' : 'one'] += Math.max(0,item.unit_price) * Math.max(1,item.quantity)
  }
  const percent = name => Math.min(100,Math.max(0,draft[name] || 0)) / 100
  const round = value => Math.round(value * 100) / 100
  const subtotal = values.one + values.monthly
  const discount = round(subtotal * percent('discount_percent'))
  const tax = round((subtotal - discount) * percent('tax_percent'))
  const grand = round(subtotal - discount + tax)
  const deposit = round(grand * percent('deposit_percent'))
  const rows = [['One-time subtotal',values.one],['Monthly recurring',values.monthly],['Discount',discount],['Tax',tax],['Grand total',grand],['Deposit due',deposit]]
  $('.summary-values').innerHTML = rows.map(([label,value]) => `<div><dt>${label}</dt><dd>${money(value,draft.currency)}</dd></div>`).join('')
  if (speak) announce('Grand total ' + money(grand,draft.currency) + ', deposit due ' + money(deposit,draft.currency))
}
function moveEditorRow(row, to) {
  const chapter = row.hasAttribute('data-chapter')
  const from = Number(chapter ? row.dataset.chapter : row.dataset.line)
  const items = chapter ? draft.sections : draft.pricing_items
  if (from === to || to < 0 || to >= items.length || saving) return
  const selected = draft.sections[active]
  const [item] = items.splice(from,1)
  items.splice(to,0,item)
  active = draft.sections.indexOf(selected)
  const focus = document.activeElement
  const selector = focus.name ? '[name="' + CSS.escape(focus.name) + '"]' : focus.hasAttribute('data-section') ? '[data-section]' : null
  render()
  const moved = $(`[data-${chapter ? 'chapter' : 'line'}="${to}"]`)
  const destination = selector && $(selector,moved)
  if (destination) destination.focus()
  else moved.focus()
  announce('Moved ' + (chapter ? item.title : item.name) + ' to position ' + (to + 1) + ' of ' + items.length)
}
for (const key of ['chapter','line']) {
  const selector = '[data-' + key + ']'
  bindDrag(view,selector,selector,(row,target) => moveEditorRow(row,Number(target.dataset[key])))
}
document.addEventListener('keydown', e => {
  if (!draft || document.querySelector('dialog[open]')) return
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
    e.preventDefault()
    if (!saving) $('#builder').requestSubmit($('[value=save]'))
  }
  const row = e.target.closest('[data-chapter],[data-line]')
  if (row && e.altKey && ['ArrowUp','ArrowDown'].includes(e.key)) {
    e.preventDefault()
    moveEditorRow(row,Number(row.dataset.chapter ?? row.dataset.line) + (e.key === 'ArrowDown' ? 1 : -1))
  }
})

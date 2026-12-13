const view = $('#view'),
  base = '/api/' + page
const definitions = {
  catalog: {
    singular: 'service',
    keys: [
      'name',
      'sku',
      'category',
      'description',
      'unit_price',
      'billing_cycle',
      'default_tax'
    ],
    columns: ['name', 'sku', 'category', 'unit_price', 'billing_cycle']
  },
  snippets: {
    singular: 'snippet',
    keys: ['title', 'category', 'body', 'locked_default'],
    columns: ['title', 'category', 'body']
  },
  clients: {
    singular: 'client',
    keys: ['name', 'company', 'email', 'phone', 'notes'],
    columns: ['name', 'company', 'email', 'proposal_count', 'signed_value']
  },
  templates: {
    singular: 'template',
    keys: ['name', 'category', 'description', 'terms_markdown'],
    columns: []
  }
}
const schema = definitions[page]
let entries = [],
  query = '',
  category = '',
  offset = 0
function edit(item) {
  const form = schema.keys
    .map((k) => {
      if (k === 'billing_cycle')
        return choice(k, ['one_time', 'monthly'], item?.[k] || 'one_time')
      if (k === 'locked_default')
        return toggle(k, 'Lock inserted chapters', item?.[k])
      const type = ['description', 'notes', 'terms_markdown', 'body'].includes(
        k
      )
        ? 'area'
        : k === 'email'
          ? 'email'
          : ['unit_price', 'default_tax'].includes(k)
            ? 'decimal'
            : 'text'
      return field(
        k,
        item?.[k] ?? (type === 'decimal' ? 0 : ''),
        type,
        pretty(k),
        [
          'name',
          'title',
          'company',
          'email',
          'sku',
          'category',
          'unit_price',
          'body'
        ].includes(k)
      )
    })
    .join('')
  const chapters =
    page === 'templates'
      ? field('chapter_title', '', 'text', 'Opening chapter title', true) +
        field('chapter_body', '', 'area', 'Opening chapter content', true)
      : ''
  const d = modal(
    (item ? 'Edit ' : 'Create ') + schema.singular,
    `<form class="stack">${form}${chapters}<button class="primary">Save ${schema.singular}</button></form>`
  )
  $('form', d).onsubmit = (e) => {
    e.preventDefault()
    const values = dataForm(e.target)
    if (page === 'templates') {
      values.sections = [
        {
          id: crypto.randomUUID(),
          title: values.chapter_title,
          body: values.chapter_body,
          kind: 'narrative',
          locked: false,
          position: 0
        }
      ]
      delete values.chapter_title
      delete values.chapter_body
    }
    if (page === 'catalog') {
      values.unit_price = Number(values.unit_price)
      values.default_tax = Number(values.default_tax)
    }
    if (page === 'snippets')
      values.locked_default = e.target.elements.locked_default.checked
    busy(e.submitter, async () => {
      await api(
        item ? base + '/' + enc(item.id) : base,
        item ? 'PUT' : 'POST',
        values
      )
      d.close()
      await reload()
      toast('Saved ' + schema.singular)
    })
  }
}
function render() {
  const found = entries.filter(
    (item) =>
      (!category || item.category === category) &&
      schema.keys.some((k) =>
        String(item[k] ?? '')
          .toLowerCase()
          .includes(query.toLowerCase())
      )
  )
  offset = Math.min(offset, Math.max(0, Math.floor((found.length - 1) / 9) * 9))
  announce(found.length + ' ' + page)
  const slice = found.slice(offset, offset + 9)
  const controls = (item) =>
    `<div class="actions" data-id="${esc(item.id)}">${page === 'clients' ? action('New proposal', 'add', 'data-task="proposal"') : ''}${page === 'templates' ? action('Preview template', 'visibility', 'data-task="preview"') : action('Edit', 'edit', 'data-task="edit"')}${action('Delete', 'delete', 'data-task="delete"')}</div>`
  $('#library-items').innerHTML =
    page === 'templates'
      ? slice.length
        ? `<div class="cards">${slice.map((item) => `<article class="panel stack"><div class="row between">${icon('layers')}${controls(item)}</div><h2>${esc(item.name)}</h2><p>${esc(item.description)}</p><small class="meta-items"><span>${esc(item.category)}</span><span>${item.sections.length} ${item.sections.length === 1 ? 'chapter' : 'chapters'}</span></small><button data-id="${esc(item.id)}" data-task="use">Use template ${icon('arrow_forward')}</button></article>`).join('')}</div>`
        : '<p>No matching templates.</p>'
      : table(
          [...schema.columns.map(k => k === 'sku' ? 'SKU' : pretty(k)), 'Actions'],
          slice.map((item) => [
            ...schema.columns.map((k) =>
              esc(
                ['signed_value', 'unit_price'].includes(k)
                  ? money(item[k])
                  : k === 'billing_cycle' ? pretty(item[k]) : String(item[k] ?? '').slice(0, 150)
              )
            ),
            controls(item)
          ])
        )
  $('#pagination').innerHTML =
    `<small>${found.length ? offset + 1 : 0} to ${Math.min(offset + 9, found.length)} of ${found.length}</small><div>${action('Previous page', 'chevron_left', `data-offset="-9" ${offset === 0 ? 'disabled' : ''}`)}${action('Next page', 'chevron_right', `data-offset="9" ${offset + 9 >= found.length ? 'disabled' : ''}`)}</div>`
}
async function reload() {
  try {
    entries = (await api(base)).items
    view.innerHTML = `<div class="list-toolbar library-toolbar"><div class="filters">${['', ...new Set(entries.map((x) => x.category).filter(Boolean))].map((s) => `<button data-category="${esc(s)}" aria-pressed="${category === s}">${esc(s || 'All')}</button>`).join('')}</div><label class="search-box">${icon('search')}<input id="library-search" type="search" placeholder="Search ${page}" aria-label="Search ${page}" value="${esc(query)}"></label><button class="primary" id="create">${icon('add')} Create ${schema.singular}</button></div><div id="library-items"></div><div class="row between" id="pagination"></div>`
    $('#create').onclick = () => edit()
    $('#library-search').oninput = (e) => {
      query = e.target.value
      offset = 0
      render()
    }
    render()
  } catch (e) {
    fail(view, e, reload)
  }
}
view.onclick = (e) => {
  const b = e.target.closest('button')
  if (!b) return
  if ('offset' in b.dataset) {
    offset += Number(b.dataset.offset)
    render()
    return
  }
  if ('category' in b.dataset) {
    category = b.dataset.category
    offset = 0
    $$('[data-category]').forEach((x) =>
      x.setAttribute('aria-pressed', x === b)
    )
    render()
    return
  }
  const item = entries.find((x) => x.id === b.closest('[data-id]')?.dataset.id)
  if (!item) return
  switch (b.dataset.task) {
    case 'edit':
      edit(item)
      break
    case 'proposal':
      location.assign('/app/proposals/new?client_id=' + enc(item.id))
      break
    case 'use':
      busy(b, async () => {
        const d = await api(base + '/' + enc(item.id) + '/use', 'POST', {})
        location.assign('/app/proposals/' + enc(d.id) + '/edit')
      })
      break
    case 'preview':
      modal(
        item.name,
        `<p>${esc(item.description)}</p>` +
          item.sections
            .map(
              (s) =>
                `<h3>${esc(s.title)}</h3><p class="rich">${esc(s.body)}</p>`
            )
            .join('')
      )
      break
    case 'delete': {
      const d = modal(
        'Delete ' + schema.singular + '?',
        `<p>${esc(item.name || item.title)}</p><button data-confirm>Delete ${schema.singular}</button>`
      )
      $('[data-confirm]', d).onclick = (e) =>
        busy(e.currentTarget, async () => {
          await api(base + '/' + enc(item.id), 'DELETE')
          d.close()
          await reload()
          toast('Deleted ' + schema.singular)
        })
      break
    }
  }
}
reload()

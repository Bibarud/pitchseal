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
const sorts = {
  catalog: { newest: 'Newest', name_asc: 'Name A to Z', price_desc: 'Price high to low', price_asc: 'Price low to high' },
  snippets: { newest: 'Newest', title_asc: 'Title A to Z', title_desc: 'Title Z to A' },
  clients: { newest: 'Newest', name_asc: 'Name A to Z', value_desc: 'Top signed value', proposals_desc: 'Most proposals' },
  templates: { newest: 'Newest', name_asc: 'Name A to Z', name_desc: 'Name Z to A' }
}[page]
const sizes = page === 'templates' ? ['9','18','36'] : ['10','25','50']
let entries = [], state, timer, revision = 0

function openLibrary() {
  const params = new URLSearchParams(location.search)
  const number = Number(params.get('page'))
  state = {
    q: params.get('q') || '',
    category: page === 'clients' ? '' : params.get('category') || '',
    sort: Object.hasOwn(sorts, params.get('sort')) ? params.get('sort') : 'newest',
    page: Number.isSafeInteger(number) && number > 0 ? number : 1,
    per_page: sizes.includes(params.get('per_page')) ? params.get('per_page') : sizes[0]
  }
  reload(true)
}

function mountLibrary() {
  view.innerHTML = `<div class="list-toolbar library-toolbar directory-tools">
    <label class="search-box">${icon('search')}<input id="library-search" type="search" placeholder="Search ${page}" aria-label="Search ${page}" value="${esc(state.q)}"></label>
    ${dropdown('sort', Object.values(sorts), sorts[state.sort], 'Sort')}
    ${dropdown('per_page', sizes, state.per_page, 'Per page')}
    <button class="primary" id="create">${icon('add')} Create ${schema.singular}</button>
    </div>${page === 'clients' ? '' : '<div class="filters categories" role="group" aria-label="Category"></div>'}
    <div id="library-items"></div><div class="row between" id="pagination"></div>`
  $('#create').onclick = () => edit()
  $('.directory-tools').oninput = ({target}) => {
    state.page = 1
    if (target.id === 'library-search') {
      state.q = target.value
      clearTimeout(timer)
      revision++
      syncLibrary($('#library-items'))
      timer = setTimeout(reload, 200)
      return
    }
    if (target.name === 'sort') state.sort = Object.keys(sorts).find(k => sorts[k] === target.value)
    else state.per_page = target.value
    reload()
  }
}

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
function render(result) {
  entries = result.items
  const categories = $('.categories')
  if (categories) {
    const options = ['', ...result.categories]
    if (!options.includes(state.category)) options.push(state.category)
    const focused = categories.contains(document.activeElement)
    categories.innerHTML = options.map(s => `<button data-category="${esc(s)}" aria-pressed="${state.category === s}">${esc(s || 'All')}</button>`).join('')
    if (focused) $('[aria-pressed=true]', categories).focus({preventScroll:true})
  }
  const controls = (item) =>
    `<div class="actions" data-id="${esc(item.id)}">${page === 'clients' ? action('New proposal', 'add', 'data-task="proposal"') : ''}${page === 'templates' ? action('Preview template', 'visibility', 'data-task="preview"') : action('Edit', 'edit', 'data-task="edit"')}${action('Delete', 'delete', 'data-task="delete"')}</div>`
  $('#library-items').innerHTML =
    page === 'templates'
      ? entries.length
        ? `<div class="cards">${entries.map((item) => `<article class="panel stack"><div class="row between">${icon('layers')}${controls(item)}</div><h2>${esc(item.name)}</h2><p>${esc(item.description)}</p><small class="meta-items"><span>${esc(item.category)}</span><span>${item.sections.length} ${item.sections.length === 1 ? 'chapter' : 'chapters'}</span></small><button data-id="${esc(item.id)}" data-task="use">Use template ${icon('arrow_forward')}</button></article>`).join('')}</div>`
        : '<p>No matching templates.</p>'
      : table(
          [...schema.columns.map(k => k === 'sku' ? 'SKU' : pretty(k)), 'Actions'],
          entries.map((item) => [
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
  const start = (result.page - 1) * result.per_page
  const range = `${result.total ? start + 1 : 0} to ${start + entries.length} of ${result.total}`
  announce('Showing ' + range + ' ' + (page === 'catalog' ? 'services' : page))
  const direction = document.activeElement.dataset.offset
  $('#pagination').innerHTML =
    `<small>${range}</small><div>${action('Previous page', 'chevron_left', `data-offset="-1" ${result.page <= 1 ? 'disabled' : ''}`)}${action('Next page', 'chevron_right', `data-offset="1" ${result.page >= result.total_pages ? 'disabled' : ''}`)}</div>`
  if (direction) ($(`[data-offset="${direction}"]:enabled`) || $('[data-offset]:enabled'))?.focus()
}
function syncLibrary(items) {
  items.setAttribute('aria-busy', 'true')
  items.inert = true
  const url = new URL(location.href)
  for (const [key,value] of Object.entries(state)) url.searchParams.set(key,value)
  history.replaceState(history.state, '', url)
}
async function reload(mount = false) {
  clearTimeout(timer)
  const current = ++revision
  const items = mount ? view : $('#library-items')
  syncLibrary(items)
  try {
    const result = await api(base + '?' + new URLSearchParams(state))
    if (current !== revision) return
    if (state.page > Math.max(1,result.total_pages)) {
      state.page = Math.max(1,result.total_pages)
      return reload(mount)
    }
    if (mount) mountLibrary()
    render(result)
  } catch (e) {
    if (current === revision) {
      $('#pagination')?.replaceChildren()
      fail(items, e, () => reload(mount))
    }
  } finally {
    if (current === revision) {
      items.inert = false
      items.removeAttribute('aria-busy')
    }
  }
}
view.onclick = (e) => {
  const b = e.target.closest('button')
  if (!b) return
  if ('offset' in b.dataset) {
    if ($('#library-items').inert) return
    state.page += Number(b.dataset.offset)
    reload()
    return
  }
  if ('category' in b.dataset) {
    state.category = b.dataset.category
    state.page = 1
    reload()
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
window.addEventListener('popstate', openLibrary)
openLibrary()

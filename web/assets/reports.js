const view = $('#view')
let pageNumber = 1,
  statusFilter = '',
  query = new URLSearchParams(location.search).get('q') || '',
  revision = 0,
  timer
function tiles(values) {
  return `<div class="kpis">${values.map(([t, v]) => `<div class="tile"><small>${esc(t)}</small><b>${esc(v ?? 0)}</b></div>`).join('')}</div>`
}
function panel(title, html) {
  return `<section class="panel"><h2>${esc(title)}</h2>${html}</section>`
}
let directoryMode = 'table'
let boardItems = []
const pendingStages = new Set()
const stageNames = ['draft','sent','viewed','signed','expired']
const sorts = {updated_desc:'Newest', updated_asc:'Oldest', value_desc:'Highest value', value_asc:'Lowest value', title_asc:'Title A to Z'}
const sizes = ['10','25','50']
let sort = 'updated_desc', perPage = '10', pager = '', bulkPending = false

function hydrateDirectory() {
  const params = new URLSearchParams(location.search)
  query = params.get('q') || ''
  statusFilter = stageNames.includes(params.get('status')) ? params.get('status') : ''
  sort = Object.hasOwn(sorts,params.get('sort')) ? params.get('sort') : 'updated_desc'
  perPage = sizes.includes(params.get('per_page')) ? params.get('per_page') : '10'
  directoryMode = params.get('view') === 'board' ? 'board' : 'table'
  const number = Number(params.get('page'))
  pageNumber = Number.isSafeInteger(number) && number > 0 ? number : 1
}

function syncDirectory() {
  $('#bulk').hidden = true
  $('.directory-tools').hidden = false
  const filters = {status:statusFilter, q:query, sort}
  const url = new URL(location.href)
  const state = {...filters, page:pageNumber, per_page:perPage, view:directoryMode}
  for (const [key,value] of Object.entries(state)) url.searchParams.set(key,value)
  history.replaceState(history.state, '', url)
  $('#export-csv').href = '/api/proposals/export?' + new URLSearchParams(filters)
}

function directoryTools() {
  return `<div class="directory-tools">
    ${dropdown('sort',Object.values(sorts),sorts[sort],'Sort')}
    ${dropdown('per_page',sizes,perPage,'Per page')}
    <a class="button" id="export-csv" download="pitchseal-proposals.csv" data-tip="Export matching proposals as CSV">${icon('arrow_downward')} Export CSV</a>
  </div><div id="bulk" role="group" aria-label="Bulk actions" hidden>
    <strong></strong><button data-bulk="sent">Mark sent</button><button data-bulk="draft">Mark draft</button>
    <button data-bulk="expired">Mark expired</button><button data-bulk="delete">Delete selected</button>
    <button data-bulk="clear">Clear selection</button>
  </div>`
}

function checkbox(label, attrs) {
  return `<button type="button" role="checkbox" aria-checked="false" aria-label="${esc(label)}" ${attrs}><span aria-hidden="true">${icon('check')}</span></button>`
}

function selection() {
  return $$('[data-select][aria-checked=true]').map(b => b.dataset.select)
}

function updateSelection() {
  const count = selection().length
  const all = $('[data-all]')
  if (all) all.setAttribute('aria-checked',count ? count === $$('[data-select]').length ? 'true' : 'mixed' : 'false')
  $('#bulk strong').textContent = count + ' selected'
  $('#bulk').hidden = !count
  $('.directory-tools').hidden = !!count
  announce(count + ' selected')
}

function bulkAction(button) {
  if (bulkPending) return
  const task = button.dataset.bulk
  if (task === 'clear') {
    $$('[data-select]').forEach(b => b.setAttribute('aria-checked','false'))
    updateSelection()
    $('[data-all]')?.focus()
    return
  }
  const ids = selection()
  if (!ids.length) return
  const deleting = task === 'delete'
  const submit = (trigger, dialog) => busy(trigger, async () => {
    bulkPending = true
    const bar = $('#bulk')
    bar.inert = true
    const results = $('#results')
    results.inert = true
    try {
      const payload = deleting ? {ids,action:'delete'} : {ids,action:'status',status:task}
      const {affected} = await api('/api/proposals/bulk','POST',payload)
      dialog?.close()
      await proposals()
      if (document.activeElement === document.body) ($('[data-all]') || $('#query')).focus()
      toast(affected + (affected === 1 ? ' proposal ' : ' proposals ') + (deleting ? 'deleted' : 'marked ' + task))
    } finally {
      bulkPending = false
      bar.inert = false
      if (!results.hasAttribute('aria-busy')) results.inert = false
    }
  })
  if (!deleting) return submit(button)
  const dialog = modal('Delete selected proposals?', `<p>This permanently deletes ${ids.length} selected ${ids.length === 1 ? 'proposal' : 'proposals'} and removes their public links.</p><form method="dialog" class="row"><button autofocus>Cancel</button><button type="button" data-confirm>Delete selected</button></form>`)
  $('[data-confirm]',dialog).onclick = e => submit(e.currentTarget,dialog)
}

function proposalsUI() {
  const dashboard = page === 'dashboard'
  return `<section class="proposal-list panel"><div class="row between list-heading"><h2>${dashboard ? 'Recent proposals' : 'Proposal directory'}</h2>${dashboard ? '<a class="view-all" href="/app/proposals">View all ' + icon('arrow_forward') + '</a>' : tabs('Proposal view',[['table','Table','results'],['board','Board','results']],directoryMode)}</div>
    <div class="list-toolbar"><div class="filters" role="group" aria-label="Proposal status">${['', 'draft', 'sent', 'viewed', 'signed', 'expired'].map((s) => `<button data-status="${s}" aria-pressed="${s === statusFilter}">${pretty(s || 'All')}</button>`).join('')}</div>
    <label class="search-box">${icon('search')}<input type="search" id="query" aria-label="Search proposals" placeholder="Search proposals" value="${esc(query)}"></label></div>${dashboard ? '' : directoryTools()}<div id="results" ${dashboard ? '' : `role="tabpanel" aria-labelledby="tab-${directoryMode}"`}></div></section>`
}
function metrics(k) {
  const value = new Intl.NumberFormat('en-US', {style: 'currency', currency: 'USD', notation: 'compact', maximumFractionDigits: 2}).format(k.pipeline_value).replace('K', 'k')
  const items = [
    ['Pipeline value', value, k.total_proposals + ' total proposals', 'payments'],
    ['Win rate', Number(k.win_rate.toFixed(1)) + '%', k.signed_count + ' signed & won', 'verified'],
    ['Awaiting signature', k.awaiting_signature, 'Open client quotes', 'contract'],
    ['Hot & viewed', k.viewed_hot, 'Active buyer interest', 'visibility']
  ]
  return `<div class="kpi-strip">${items.map(([label, value, detail, glyph]) => `<article class="metric"><span>${esc(label)}</span>${icon(glyph)}<b>${esc(value)}</b><small>${esc(detail)}</small></article>`).join('')}</div>`
}
function stages(rows, total) {
  return rows.map(({status, count}) => {
    const share = total ? count / total * 100 : 0
    return `<div class="stage" data-stage="${esc(status)}"><span>${esc(pretty(status))}</span><div class="stage-track"><i style="width:${share}%"></i></div><b>${count}</b><small>${Math.round(share)}%</small></div>`
  }).join('')
}
async function buyerFeed(data) {
  const details = await Promise.allSettled(data.recent_proposals.map((p) => api('/api/proposals/' + enc(p.id))))
  const clientUpdates = details.flatMap((result) => {
    if (result.status !== 'fulfilled') return []
    const p = result.value
    const signatures = p.signatures.map((entry) => ({
      id: entry.id, proposal_id: p.id, proposal_title: p.title, event_type: 'signed',
      viewer_name: entry.signer_name, created_at: entry.signed_at
    }))
    const messages = p.comments.filter((c) => c.author_role === 'client').map((c) => ({...c, proposal_title: p.title, event_type: 'message'}))
    return [...messages, ...signatures]
  })
  const types = {open: ['visibility', 'Viewed proposal'], signed: ['verified', 'Signed proposal'], message: ['chat', 'Sent a message']}
  const events = [...data.recent_events, ...clientUpdates].filter((e) => Object.hasOwn(types, e.event_type)).toSorted((a,b) => Date.parse(b.created_at) - Date.parse(a.created_at))
  const seen = new Set()
  const activity = events.filter((e) => {
    const key = e.event_type === 'message' ? e.id : JSON.stringify([e.event_type, e.proposal_id, e.viewer_name || e.viewer_email || e.session_id])
    if (seen.has(key)) return false
    seen.add(key)
    return true
  })
  return activity.slice(0, 4).map((e) => {
    const [glyph, label] = types[e.event_type]
    const minutes = Math.max(0, Math.floor((Date.now() - Date.parse(e.created_at)) / 60000))
    const when = minutes < 1 ? 'Now' : minutes < 60 ? minutes + 'm' : minutes < 1440 ? Math.floor(minutes / 60) + 'h' : Math.floor(minutes / 1440) + 'd'
    return `<article class="buyer-event" data-kind="${e.event_type}">${icon(glyph)}<div><strong>${esc(e.proposal_title)}</strong><small>${esc([e.author_name || e.viewer_name, label].filter(Boolean).join(': '))}</small>${e.body ? '<p>' + esc(e.body) + '</p>' : ''}</div><time datetime="${esc(e.created_at)}">${when}</time></article>`
  }).join('') || '<p>No buyer activity yet.</p>'
}
async function proposals(initialPage) {
  const current = ++revision,
    el = $('#results')
  clearTimeout(timer)
  const directory = page === 'proposals'
  if (directory) syncDirectory()
  const direction = document.activeElement.dataset.pageby
  el.inert = true
  el.setAttribute('aria-busy', 'true')
  if (!el.hasChildNodes()) el.innerHTML = '<div class="skeleton-panel results-skeleton"><i></i><i></i><i></i></div>'
  try {
    const d = initialPage || await api('/api/proposals?' + new URLSearchParams({
      status:statusFilter, q:query, sort, page:pageNumber, per_page:directory ? perPage : 5
    }))
    if (current !== revision) return
    if (pageNumber > Math.max(1,d.total_pages)) {
      pageNumber = Math.max(1,d.total_pages)
      return proposals()
    }
    const start = (pageNumber - 1) * (directory ? perPage : 5)
    const range = `${d.total ? start + 1 : 0} to ${start + d.items.length} of ${d.total} proposals`
    announce('Showing ' + range)
    pager = `<div class="pagination row between"><small>${directory ? range : d.total + ' proposals'}</small><div class="row">${action('Previous page', 'chevron_left', `data-pageby="-1" ${pageNumber <= 1 ? 'disabled' : ''}`)}<span>${pageNumber} / ${Math.max(1, d.total_pages)}</span>${action('Next page', 'chevron_right', `data-pageby="1" ${pageNumber >= d.total_pages ? 'disabled' : ''}`)}</div></div>`
    if (directoryMode === 'board') {
      boardItems = d.items
      drawBoard()
      return
    }
    const rows = d.items.map((p) => {
      const late = p.overdue
      return [
        ...(directory ? [checkbox('Select ' + p.title, `data-select="${esc(p.id)}"`)] : []),
        `<a href="/app/proposals/${enc(p.id)}/edit"><strong>${esc(p.title)}</strong></a><small class="client-name">${esc(p.client_company || p.client_name)}</small>`,
        badge(p.status) + (late ? ' ' + badge('overdue') : ''),
        esc(
          money(p.grand_total ?? p.total ?? p.totals?.grand_total, p.currency)
        ),
        `<div class="actions" data-id="${esc(p.id)}" data-slug="${esc(p.slug)}">${[
          ['Edit', 'edit'],
          ['Preview', 'visibility'],
          ['Analytics', 'bar_chart'],
          ['Duplicate', 'file_copy'],
          ['Copy link', 'link'],
          ['Delete', 'delete']
        ]
          .map(([label, g]) => action(label, g, `data-act="${g}"`))
          .join('')}</div>`
      ]
    })
    const headers = ['Proposal','Status','Value','Actions']
    if (directory) headers.unshift('Select')
    el.innerHTML = table(headers, rows) + pager
    if (directory && rows.length) $('th',el).innerHTML = checkbox('Select all visible proposals','data-all') + '<span>Select all</span>'
  } catch (e) {
    if (current === revision) fail(el, e, () => proposals())
  } finally {
    if (current === revision) {
      el.inert = false
      el.removeAttribute('aria-busy')
      if (direction) ($(`[data-pageby="${direction}"]:enabled`) || $('[data-pageby]:enabled'))?.focus()
    }
  }
}
function bindList(initialPage) {
  const switcher = $('.proposal-list [role=tablist]')
  if (switcher) {
    $('#bulk').onclick = e => {
      const button = e.target.closest('[data-bulk]')
      if (button) bulkAction(button)
    }
    $('.directory-tools').oninput = ({target}) => {
      if (target.name === 'sort') sort = Object.keys(sorts).find(k => sorts[k] === target.value)
      else perPage = target.value
      pageNumber = 1
      proposals()
    }
    switcher.onclick = e => {
      const tab = e.target.closest('[role=tab]')
      if (!tab) return
      directoryMode = tab.id.slice(4)
      selectTab(tab)
      pageNumber = 1
      $('#results').setAttribute('aria-labelledby',tab.id)
      proposals()
    }
  }
  $('#query').oninput = (e) => {
    query = e.target.value
    pageNumber = 1
    clearTimeout(timer)
    revision++
    $('#results').inert = true
    $('#results').setAttribute('aria-busy','true')
    if (switcher) syncDirectory()
    timer = setTimeout(proposals, 200)
  }
  $('.filters').onclick = (e) => {
    const b = e.target.closest('button')
    if (!b) return
    statusFilter = b.dataset.status
    pageNumber = 1
    $$('.filters button').forEach((x) =>
      x.setAttribute('aria-pressed', x === b)
    )
    proposals()
  }
  $('#results').onclick = (e) => {
    const b = e.target.closest('button')
    if (!b) return
    if (b.matches('[role=checkbox]')) {
      const checked = b.getAttribute('aria-checked') !== 'true'
      const targets = b.hasAttribute('data-all') ? $$('[data-select]') : [b]
      targets.forEach(x => x.setAttribute('aria-checked',checked))
      updateSelection()
      return
    }
    if (b.dataset.pageby) {
      pageNumber += Number(b.dataset.pageby)
      proposals()
      return
    }
    const row = b.closest('[data-id]')
    if (!row) return
    const base = '/app/proposals/' + enc(row.dataset.id),
      endpoint = '/api/proposals/' + enc(row.dataset.id),
      pub = '/p/' + enc(row.dataset.slug)
    switch (b.dataset.act) {
      case 'edit':
        location.assign(base + '/edit')
        break
      case 'bar_chart':
        location.assign(base + '/analytics')
        break
      case 'visibility':
        location.assign(pub)
        break
      case 'link':
        busy(b, async () => {
          await navigator.clipboard.writeText(location.origin + pub)
          toast('Proposal link copied')
        })
        break
      case 'file_copy':
        busy(b, async () => {
          await api(endpoint + '/duplicate', 'POST', {})
          await loadReports()
          toast('Draft duplicated')
        })
        break
      case 'delete': {
        const d = modal(
          'Delete this proposal?',
          `<p>This removes the proposal and its public link.</p><button data-confirm>Delete proposal</button>`
        )
        $('[data-confirm]', d).onclick = (e) =>
          busy(e.currentTarget, async () => {
            await api(endpoint, 'DELETE')
            d.close()
            pageNumber = 1
            await loadReports()
            toast('Proposal deleted')
          })
        break
      }
    }
  }
  return proposals(initialPage)
}
async function loadReports() {
  try {
    if (page === 'dashboard') {
      const d = await api('/api/dashboard'),
        k = d.kpis
      const feed = await buyerFeed(d)
      view.innerHTML = metrics(k) + `<div class="work-grid">${proposalsUI()}<aside class="stack">${panel('Pipeline by stage', stages(d.stage_breakdown, k.total_proposals))}${panel('Live buyer activity', '<div id="buyer-feed">' + feed + '</div>')}</aside></div>`
      const initialPage = !query && !statusFilter && pageNumber === 1 ? {
        items: d.recent_proposals.slice(0, 5), total: k.total_proposals, total_pages: Math.ceil(k.total_proposals / 5)
      } : null
      await bindList(initialPage)
    } else if (page === 'proposals') {
      view.innerHTML = proposalsUI()
      await bindList()
    } else if (page === 'analytics') {
      const d = await api('/api/analytics/overview')
      view.innerHTML =
        `<div class="split">${panel(
          'Conversion funnel',
          bars(
            Object.entries(d.funnel).map(([stage, count]) => ({
              stage,
              count
            })),
            'stage',
            'count'
          )
        )}${panel(
          'Monthly signed revenue',
          bars(d.monthly_signed, 'month', 'value', (v) => money(v))
        )}</div>` +
        panel(
          'Most engaging sections',
          bars(d.top_sections, 'section_title', 'avg_seconds', (v) => v + ' s')
        ) +
        panel('Live buyer signals', recordList(d.recent_signals))
    } else {
      const base = '/api/proposals/' + id,
        d = await api(base + '/analytics'),
        s = d.summary
      view.innerHTML =
        `<div class="row between"><h2>${esc(d.proposal.title)}</h2>${badge(d.proposal.status)}</div>` +
        tiles([
          ['Views', s.total_views],
          ['Unique viewers', s.unique_sessions],
          ['Reading time', s.total_seconds + ' s'],
          ['Pricing edits', s.pricing_changes]
        ]) +
        panel(
          'Chapter engagement',
          bars(d.section_engagement, 'title', 'total_seconds', (v) => v + ' s')
        ) +
        `<div class="split">${panel('Viewer sessions', recordList(d.sessions || Array.from(new Map((d.events || []).filter((x) => x.session_id).map((x) => [x.session_id, { session_id: x.session_id, viewer_name: x.viewer_name, viewer_email: x.viewer_email }])).values())))}${panel('Event audit trail', recordList(d.events))}</div>` +
        panel(
          'Discussion',
          recordList(d.comments) +
            `<form id="reply" class="stack">${field('author_name', '', 'text', 'Your name', true)}${field('body', '', 'area', 'Reply', true)}<button class="primary">Send reply</button></form>`
        ) +
        panel(
          'Kickoff intake',
          d.onboarding
            ? recordList([d.onboarding])
            : '<p>No intake submitted yet.</p>'
        ) +
        (d.signatures || []).map(certificate).join('')
      $('#reply').onsubmit = (e) => {
        e.preventDefault()
        busy(e.submitter, async () => {
          await api(base + '/comments', 'POST', {
            ...dataForm(e.target),
            author_role: 'agency'
          })
          await loadReports()
          toast('Reply sent')
        })
      }
    }
  } catch (e) {
    fail(view, e, loadReports)
  }
}
if (page === 'proposals') {
  hydrateDirectory()
  window.addEventListener('popstate', () => {
    hydrateDirectory()
    loadReports()
  })
}
loadReports()

if (page === 'dashboard') {
  let refreshing = false
  async function refreshActivity() {
    const feed = $('#buyer-feed')
    if (document.hidden || refreshing || !feed) return
    refreshing = true
    try {
      const data = await api('/api/dashboard')
      feed.innerHTML = await buyerFeed(data)
    } catch {
      return
    } finally {
      refreshing = false
    }
  }
  setInterval(refreshActivity, 60000)
  document.addEventListener('visibilitychange', refreshActivity)
}
function drawBoard(focusId) {
  const el = $('#results')
  el.innerHTML = '<div class="pipeline">' + stageNames.map(stage => {
    const items = boardItems.filter(p => p.status === stage || (stage === 'signed' && p.status === 'paid'))
    const totals = new Map()
    for (const p of items) totals.set(p.currency,(totals.get(p.currency) || 0) + p.grand_total)
    const value = [...totals].map(([currency,n]) => money(n,currency)).join(' + ') || money(0)
    return `<section class="lane" data-lane="${stage}" aria-label="${pretty(stage)}"><header><h3>${pretty(stage)} <small>${items.length}</small></h3><span class="mono">${esc(value)}</span></header>${items.map(p => `<article class="deal" tabindex="-1" draggable="${!pendingStages.has(p.id)}" aria-busy="${pendingStages.has(p.id)}" data-proposal="${esc(p.id)}"><span class="grip" aria-hidden="true">${icon("drag_indicator")}</span><a draggable="false" href="/app/proposals/${enc(p.id)}/edit">${esc(p.title)}</a><small>${esc(p.client_company || p.client_name)}</small><strong class="mono">${money(p.grand_total,p.currency)}</strong>${dropdown('stage-' + esc(p.id),stageNames,stage,'Move stage')}</article>`).join('')}</section>`
  }).join('') + '</div>' + pager
  for (const card of $$('.deal[aria-busy=true]',el)) $('button',card).disabled = true
  if (focusId) $('.deal[data-proposal="' + CSS.escape(focusId) + '"]',el)?.focus()
}
async function changeStage(card, stage) {
  const key = card.dataset.proposal
  const p = boardItems.find(p => p.id === key)
  if (!p || p.status === stage || pendingStages.has(key)) return
  const old = p.status
  pendingStages.add(key)
  p.status = stage
  drawBoard(key)
  let message
  try {
    await api('/api/proposals/' + enc(key) + '/status','PATCH',{status:stage})
    message = 'Moved ' + p.title + ' to ' + pretty(stage)
  } catch (e) {
    p.status = old
    toast(e.message)
  } finally {
    pendingStages.delete(key)
    if (directoryMode === 'board') {
      const restore = document.activeElement.closest('.deal')?.dataset.proposal === key
      if (message && (statusFilter || sort.startsWith('updated_'))) {
        await proposals()
        if (restore && document.activeElement === document.body) {
          ($('.deal[data-proposal="' + CSS.escape(key) + '"]') || $('#tab-board')).focus()
        }
      } else {
        const latest = boardItems.find(item => item.id === key)
        if (latest) latest.status = p.status
        drawBoard(restore ? key : null)
      }
    }
    if (message) announce(message)
  }
}
if (page === 'proposals') {
  bindDrag(view,'.deal','.lane',(card,lane) => changeStage(card,lane.dataset.lane))
  view.addEventListener('input',e => {
    const card = e.target.closest('.deal')
    if (card) changeStage(card,e.target.value)
  })
}

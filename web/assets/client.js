const base = '/api/public/proposals/' + enc(decodeURIComponent(parts.at(-1))),
  sessionKey = 'pitchseal-session:' + base
const session = sessionStorage.getItem(sessionKey) || crypto.randomUUID()
sessionStorage.setItem(sessionKey, session)
let proposal,
  agency,
  identity = {},
  current = null,
  since = 0,
  tracking = false,
  pricingPending = false,
  signatureStarted = false,
  observer
const post = (suffix, payload) => api(base + '/' + suffix, 'POST', payload)
const track = (event_type, extra = {}) => ({
  session_id: session,
  ...identity,
  event_type,
  ...extra
})
function flush() {
  if (!current || !since) return
  const secs = Math.floor((performance.now() - since) / 1000)
  if (!secs) return
  since += secs * 1000
  const data = JSON.stringify(
    track('section_time', {
      section_id: current.dataset.key,
      section_title: current.dataset.title,
      duration_seconds: secs
    })
  )
  if (
    !navigator.sendBeacon(
      base + '/track',
      new Blob([data], { type: 'application/json' })
    )
  )
    fetch(base + '/track', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: data,
      keepalive: true
    }).catch(() => {})
}
function updateChapter() {
  if (document.hidden) return
  const blocks = $$('.clientdoc>[data-key]'),
    line = $('.clientbar').getBoundingClientRect().bottom + 80
  const active =
    blocks.filter((x) => x.getBoundingClientRect().top <= line).at(-1) ||
    blocks[0]
  if (!active || active === current) return
  flush()
  current = active
  since = performance.now()
  $$('.chapter').forEach((a) =>
    a.classList.toggle('active', a.hash === '#' + active.id)
  )
}
function analytics() {
  observer?.disconnect()
  observer = new IntersectionObserver(updateChapter, {
    threshold: [0, 0.3, 0.8]
  })
  $$('.clientdoc>[data-key]').forEach((x) => observer.observe(x))
  updateChapter()
  if (tracking) return
  tracking = true
  post('track', track('open')).catch(() => {})
  setInterval(flush, 6000)
  addEventListener('pagehide', () => {
    flush()
    since = 0
  })
  addEventListener('pageshow', () => {
    if (current) since = performance.now()
  })
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      flush()
      since = 0
    } else since = performance.now()
  })
  addEventListener('scroll', updateChapter, { passive: true })
}
function gate(payload) {
  main.innerHTML = `<header class="clientbar">${brand}</header><section class="band landing"><h1>${esc(payload.proposal.title)}</h1><button id="access">Open proposal</button></section>`
  function openGate() {
    const d = modal(
      'Access proposal',
      `<form class="stack">${payload.locked_by_passcode ? field('passcode', '', 'password', 'Passcode', true) : ''}${payload.require_viewer_identity ? field('viewer_name', '', 'text', 'Your name', true) + field('viewer_email', '', 'email', 'Work email', true) : ''}<output role="status"></output><button class="primary">Continue</button></form>`
    )
    $('form', d).onsubmit = (e) => {
      e.preventDefault()
      const data = dataForm(e.target)
      busy(e.submitter, async () => {
        try {
          const unlocked = await post('unlock', data)
          identity = {
            viewer_name: data.viewer_name,
            viewer_email: data.viewer_email
          }
          d.close()
          show(unlocked)
        } catch (err) {
          $('output', d).textContent = err.message
        }
      })
    }
  }
  $('#access').onclick = openGate
  openGate()
}
async function loadClient() {
  try {
    const d = await api(base)
    if (d.locked_by_passcode || d.require_viewer_identity) gate(d)
    else show(d)
  } catch (e) {
    fail(main, e, loadClient)
  }
}
function total(v) {
  return money(v, proposal.currency)
}
function fixed() {
  return ['signed', 'paid', 'expired'].includes(proposal.status)
}
function summary() {
  return `<div class="stack">${[
    ['One-time services', 'one_time_subtotal'],
    ['Monthly recurring', 'recurring_monthly'],
    ['Subtotal', 'subtotal'],
    ['Discount', 'discount_amount'],
    ['Tax', 'tax_amount'],
    ['Grand total', 'grand_total'],
    ['Deposit due', 'deposit_due']
  ]
    .map(
      ([label, k]) =>
        `<div class="row between"><span>${label}</span><b class="mono">${total(proposal.totals[k])}</b></div>`
    )
    .join('')}</div>`
}
function prices() {
  const items = proposal.pricing_items
  function select(x, i) {
    return x.tier_group
      ? `<button data-tier="${i}" aria-pressed="${x.selected}" ${fixed() ? 'disabled' : ''} class="${x.selected ? 'selected' : ''}">${x.selected ? 'Selected' : 'Select package'}</button>`
      : x.optional
        ? toggle('opt' + i, 'Include add-on', x.selected)
        : 'Included'
  }
  function qty(x, i) {
    return x.editable_qty
      ? `<div class="row stepper">${action('Decrease quantity for ' + x.name, 'remove', `data-qty="${i}" data-by="-1" ${x.quantity <= 1 || fixed() ? 'disabled' : ''}`)}<b>${x.quantity}</b>${action('Increase quantity for ' + x.name, 'add', `data-qty="${i}" data-by="1" ${x.quantity >= 999 || fixed() ? 'disabled' : ''}`)}</div>`
      : String(x.quantity)
  }
  const cells = items.map((x, i) => [
    `<b>${esc(x.name)}</b><p>${esc(x.description)}</p>`,
    total(x.unit_price) + (x.billing_cycle === 'monthly' ? ' / month' : ''),
    qty(x, i),
    select(x, i)
  ])
  $('#pricing-body').innerHTML =
    `<fieldset ${fixed() ? 'disabled' : ''}>${proposal.pricing_mode === 'table' ? table(['Service', 'Rate', 'Quantity', 'Selection'], cells) : `<div class="cards">${cells.map((c) => `<article class="panel stack">${c.map((v) => `<div>${v}</div>`).join('')}</article>`).join('')}</div>`}</fieldset><div class="panel">${summary()}</div>`
  $('#running').textContent = total(proposal.totals.grand_total)
  $('#due').textContent = total(proposal.totals.deposit_due)
}
async function changePrice(index, change, tier) {
  if (pricingPending || fixed()) return
  pricingPending = true
  const el = $('#pricing-body')
  const control = document.activeElement
  const selector = control.matches('[data-qty]') ? `[data-qty="${index}"][data-by="${control.dataset.by}"]` : control.matches('[data-tier]') ? `[data-tier="${index}"]` : `[name="opt${index}"]`
  el.inert = true
  $('#price-status').innerHTML = spin
  const items = proposal.pricing_items.map((x, i) => ({
    id: x.id,
    selected: x.selected,
    quantity: x.quantity,
    ...(index === i ? change : {})
  }))
  try {
    const d = await post('pricing', {
      session_id: session,
      selected_tier_id: tier,
      items
    })
    Object.assign(proposal, d)
    announce("Grand total " + total(proposal.totals.grand_total) + ", deposit due " + total(proposal.totals.deposit_due))
  } catch (e) {
    toast(e.message)
  } finally {
    prices()
    el.inert = false
    const next = $(selector,el)
    if (next?.disabled) $(`[data-qty="${index}"]:enabled`,el)?.focus()
    else next?.focus()
    $('#price-status').textContent = ''
    pricingPending = false
  }
}
function comments(section_id) {
  const d = modal(
    'Client discussion',
    `<div id="thread">${thread()}</div><form class="stack">${field('author_name', identity.viewer_name, 'text', 'Your name', true)}${field('author_email', identity.viewer_email, 'email', 'Email')}${field('body', '', 'area', 'Your question', true)}<output></output><button class="primary">Post question</button></form>`,
    true
  )
  $('form', d).onsubmit = (e) => {
    e.preventDefault()
    const f = e.target
    busy(e.submitter, async () => {
      const c = await post('comments', { ...dataForm(f), section_id })
      proposal.comments.push(c)
      $('#thread', d).innerHTML = thread()
      f.elements.body.value = ''
      $('output', f).textContent = 'Question posted'
    })
  }
}
function thread() {
  return proposal.comments.length
    ? proposal.comments
        .map(
          (c) =>
            `<article class="record"><strong>${esc(c.author_name)}</strong><p>${esc(c.body)}</p></article>`
        )
        .join('')
    : '<p>No questions yet.</p>'
}
function signing() {
  if (proposal.signatures.length)
    return (
      proposal.signatures.map(certificate).join('') +
      (proposal.onboarding_enabled
        ? '<section id="onboard" class="panel no-print"></section>'
        : '')
    )
  if (fixed()) return `<p>This proposal is ${esc(proposal.status)}.</p>`
  return `<form class="panel stack" id="sign-form"><input type="hidden" name="signature_type" value="typed">${tabs('Signature method',[['typed','Type','typed-panel'],['drawn','Draw','drawing']],'typed')}${field('signer_name', identity.viewer_name, 'text', 'Full name', true)}${field('signer_title', '', 'text', 'Title or role', true)}${field('signer_email', identity.viewer_email, 'email', 'Email', true)}<div id="typed-panel" role="tabpanel" aria-labelledby="tab-typed"><output class="sig" aria-label="Signature preview" id="ink"></output></div><div id="drawing" role="tabpanel" aria-labelledby="tab-drawn" hidden><canvas class="signature-pad" width="1080" height="280" aria-label="Draw your signature"></canvas><button type="button" id="clear">Clear drawing</button></div>${toggle('accepted_terms', 'I accept the proposal and its terms.')}<button class="primary">Accept &amp; sign proposal</button></form>`
}
function bindSign() {
  const f = $('#sign-form')
  if (!f) return
  let drawn = false,
    pointer = null
  const canvas = $('canvas', f),
    ctx = canvas.getContext('2d')
  function point(e) {
    const r = canvas.getBoundingClientRect()
    return [
      ((e.clientX - r.left) * canvas.width) / r.width,
      ((e.clientY - r.top) * canvas.height) / r.height
    ]
  }
  canvas.onpointerdown = (e) => {
    pointer = e.pointerId
    canvas.setPointerCapture(pointer)
    ctx.beginPath()
    ctx.moveTo(...point(e))
    ctx.lineWidth = 3
    ctx.lineCap = 'round'
  }
  canvas.onpointermove = (e) => {
    if (e.pointerId !== pointer) return
    ctx.lineTo(...point(e))
    ctx.stroke()
    drawn = true
  }
  canvas.onpointerup = canvas.onpointercancel = () => (pointer = null)
  $('#clear').onclick = () => {
    ctx.clearRect(0, 0, canvas.width, canvas.height)
    drawn = false
    announce('Signature cleared')
  }
  function preview() {
    const type = f.elements.signature_type.value
    $('#typed-panel').hidden = type !== 'typed'
    $('#drawing').hidden = type !== 'drawn'
    $('#ink').textContent = f.elements.signer_name.value
  }
  $('[role=tablist]',f).onclick = e => {
    const tab = e.target.closest('[role=tab]')
    if (!tab) return
    selectTab(tab)
    f.elements.signature_type.value = tab.id.slice(4)
    preview()
  }
  f.oninput = preview
  preview()
  f.onfocusin = () => {
    if (!signatureStarted) {
      signatureStarted = true
      post('track', track('sign_started')).catch(() => {})
    }
  }
  f.onsubmit = (e) => {
    e.preventDefault()
    const data = dataForm(f)
    if (pricingPending) {
      toast('Wait for the pricing update to finish')
      return
    }
    if (!f.elements.accepted_terms.checked) {
      toast('Accept the terms before signing')
      return
    }
    if (data.signature_type === 'drawn' && !drawn) {
      toast('Draw a signature first')
      return
    }
    f.inert = true
    $('#pricing-body').inert = true
    busy(e.submitter, async () => {
      const d = await post('sign', {
        ...data,
        accepted_terms: true,
        signature_data:
          data.signature_type === 'drawn'
            ? canvas.toDataURL('image/png')
            : data.signer_name.trim()
      })
      proposal = d.proposal
      if (!proposal.signatures.length) proposal.signatures = [d.signature]
      render()
      $('#sign').scrollIntoView()
      toast('Proposal signed')
    }).finally(() => {
      f.inert = false
      $('#pricing-body').inert = false
    })
  }
}
function onboarding() {
  const el = $('#onboard')
  if (!el) return
  let step = proposal.onboarding_submission ? 3 : 1,
    payment = 'later'
  function draw(moveFocus = false) {
    const paymentUrl = safeUrl(agency.payment_link),
      booking = safeUrl(proposal.booking_url || agency.booking_url)
    el.innerHTML =
      step === 1
        ? `<h2>1. Arrange your deposit</h2><p>Deposit due <b>${total(proposal.totals.deposit_due)}</b></p>${paymentUrl ? `<a class="button" href="${paymentUrl}" target="_blank" rel="noopener">Open payment page ${icon('arrow_outward')}</a>` : ''}<p class="rich">${esc(agency.bank_details)}</p><div class="row"><button data-pay="initiated">Payment initiated</button><button data-pay="bank_transfer">Bank transfer</button><button data-pay="later">Pay later</button></div>`
        : step === 2
          ? `<h2>2. Kickoff intake</h2><form class="stack">${field('billing_company', proposal.client_company, 'text', 'Billing company', true)}${field('billing_email', proposal.client_email, 'email', 'Billing email', true)}${field('asset_links', '', 'area', 'Project asset links')}${field('kickoff_notes', '', 'area', 'Primary contact and kickoff notes')}<button class="primary">Submit intake</button></form>`
          : `<h2>3. Book your kickoff</h2><p>Your signed proposal and intake are on file.</p><div class="row">${booking ? `<a class="button primary" href="${booking}" target="_blank" rel="noopener">Book kickoff call</a>` : '<span>Contact your agency to schedule the kickoff.</span>'}<button data-print>${icon('print')} Print signed PDF</button></div>`
    const progress = document.createElement("progress")
    progress.max = 3
    progress.value = step
    progress.setAttribute("aria-label", "Kickoff step " + step + " of 3")
    const heading = $('h2', el)
    heading.after(progress)
    if (moveFocus) {
      heading.tabIndex = -1
      heading.focus()
      announce(heading.textContent)
    }
    if (step === 1)
      $$('[data-pay]', el).forEach(
        (b) =>
          (b.onclick = () => {
            payment = b.dataset.pay
            step = 2
            draw(true)
          })
      )
    if (step === 2)
      $('form', el).onsubmit = (e) => {
        e.preventDefault()
        busy(e.submitter, async () => {
          proposal.onboarding_submission = await post('onboarding', {
            ...dataForm(e.target),
            payment_status: payment
          })
          step = 3
          draw(true)
        })
      }
  }
  draw()
}
function show(d) {
  proposal = d.proposal
  agency = d.workspace_brand
  const colors = {
    indigo: 'var(--indigo)',
    rose: '#b94b70',
    amber: '#9d650e',
    slate: '#59667c'
  }
  if (colors[proposal.accent_theme])
    main.style.setProperty('--accent', colors[proposal.accent_theme])
  document.title = proposal.title + ' | PitchSeal'
  render()
}
function render() {
  flush()
  current = null
  since = 0
  const chapters = [
    ['overview', 'Overview'],
    ...proposal.sections.map((s, i) => ['chapter-' + i, s.title]),
    ['pricing', 'Investment'],
    ['sign', 'Terms & signature']
  ]
  const links = chapters
    .map(
      ([key, title]) => `<a href="#${key}" class="chapter">${esc(title)}</a>`
    )
    .join('')
  main.innerHTML = `<header class="clientbar"><div class="row">${brand}<b class="desktop">${esc(proposal.title)}</b></div><div class="row"><div><small>Total</small> <b class="mono" id="running"></b></div><div><small>Deposit</small> <b id="due"></b></div><a class="button primary" href="#sign">${fixed() ? 'View agreement' : 'Review & sign'}</a>${themeButton()}${action('Browse chapters', 'menu', 'data-chapters')}</div></header><div class="clientlayout"><aside class="chapters" aria-label="Proposal chapters">${agency.logo_data_url ? `<img width="96" height="48" class="client-logo" alt="${esc(agency.agency_name)} logo" src="${esc(agency.logo_data_url)}">` : ''}<h3>${esc(agency.agency_name)}</h3>${badge(proposal.status)}<nav aria-label="Primary navigation">${links}</nav><button data-question>${icon('chat')} Ask a question</button></aside><article class="clientdoc"><section class="cover" id="overview" data-key="overview" data-title="Overview"><strong>${esc(agency.agency_name)}</strong><div><h1>${esc(proposal.title)}</h1><div class="meta-items"><span>${esc(proposal.client_company)}</span>${proposal.valid_until ? '<span>Valid until ' + esc(proposal.valid_until) + '</span>' : ''}</div></div></section><p>${esc(proposal.cover_subtitle)}</p>${proposal.sections.map((s, i) => `<section class="${s.kind === 'case_study' ? 'case_study' : ''}" id="chapter-${i}" data-key="${esc(s.id)}" data-title="${esc(s.title)}"><h2>${esc(s.title)}</h2>${narrative(s)}<button data-question="${esc(s.id)}" class="no-print">${icon('chat')} Ask about this chapter</button></section>`).join('')}<section id="pricing" data-key="pricing" data-title="Investment"><h2>Investment <span id="price-status" class="loading-icon"></span></h2><div class="stack" id="pricing-body"></div></section><section id="sign" data-key="sign" data-title="Terms and signature"><h2>${icon('lock')} Terms &amp; signature</h2><div class="rich">${esc(proposal.terms_markdown)}</div>${signing()}</section></article></div>`
  $('[data-chapters]').onclick = () => {
    const d = modal('Proposal chapters', links, true)
    d.addEventListener('click', (e) => {
      if (e.target.closest('a')) d.close()
    })
  }
  $$('[data-question]').forEach(
    (b) => (b.onclick = () => comments(b.dataset.question || null))
  )
  prices()
  $('#pricing-body').onchange = (e) => {
    if (e.target.name.startsWith('opt'))
      changePrice(Number(e.target.name.slice(3)), {
        selected: e.target.checked
      })
  }
  $('#pricing-body').onclick = (e) => {
    const b = e.target.closest('button')
    if (!b) return
    if ('tier' in b.dataset)
      changePrice(
        Number(b.dataset.tier),
        {},
        proposal.pricing_items[Number(b.dataset.tier)].id
      )
    if ('qty' in b.dataset) {
      const i = Number(b.dataset.qty)
      changePrice(i, {
        quantity: proposal.pricing_items[i].quantity + Number(b.dataset.by)
      })
    }
  }
  bindSign()
  onboarding()
  analytics()
}
loadClient()

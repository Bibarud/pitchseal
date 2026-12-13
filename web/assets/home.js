$('[data-home-menu]').onclick = () => {
  const d = modal(
    'Explore PitchSeal',
    `<div class="stack">${$('.sitehead nav').innerHTML}<a href="/app/dashboard">Agency portal</a></div>`,
    true
  )
  d.addEventListener('click', (e) => {
    if (e.target.closest('a')) d.close()
  })
}
function quoteDemo(event) {
  const scale = $('#packages input:checked').value === 'Scale'
  $('#investment').textContent = money((scale ? 24500 : 14500) + ($('#qa-sprint').checked ? 2400 : 0))
  if (event) {
    $('#investment').classList.add('price-updated')
    announce('Project investment ' + $('#investment').textContent)
  }
}
$('#investment').onanimationend = e => e.target.classList.remove('price-updated')
$('#qa-sprint').onchange = quoteDemo
$('#packages').onchange = quoteDemo
quoteDemo()
$('#demo-sign').onclick = () => {
  $('#sample-signature').hidden = !$('#sample-signature').hidden
  const expanded = !$('#sample-signature').hidden
  $('#demo-sign').setAttribute('aria-expanded', String(expanded))
  $('#demo-sign').textContent = expanded ? 'Hide signature' : 'Preview signature'
  if (expanded) $('#sample-name').focus()
}
$('#sample-name').oninput = (e) =>
  ($('#sample-ink').textContent = e.target.value)
api('/api/public/proposals/nordstream-ott-suite')
  .then((d) => {
    if (d.proposal?.title && !d.locked_by_passcode)
      $('.hero a.primary').setAttribute(
        'aria-label',
        'Open live proposal: ' + d.proposal.title
      )
  })
  .catch(() => {})
$('#launch').onchange = e => {
  $('#launch-price').textContent = money(8400 + (e.target.checked ? 1200 : 0))
  announce('Project investment ' + $('#launch-price').textContent)
}
const steps = ['Review the deposit and choose how to pay.', 'Share billing details, project assets and kickoff notes.', 'Choose a time for your first project call.']
$('.step-switch').onclick = e => {
  if (!e.target.matches('button')) return
  $$('.step-switch button').forEach(b => b.setAttribute('aria-pressed', b === e.target))
  $('#step-copy').textContent = steps[Number(e.target.dataset.step)]
  announce($('#step-copy').textContent)
}
const blocks = $('#blocks')
function moveBlock(row, target) {
  if (!target) return
  const after = [...blocks.children].indexOf(row) < [...blocks.children].indexOf(target)
  const focused = document.activeElement
  target[after ? 'after' : 'before'](row)
  updateBlocks()
  if (row.contains(focused)) (focused.disabled ? $('button:enabled', row) : focused).focus()
  announce('Moved ' + $('span', row).textContent + ' to position ' + ([...blocks.children].indexOf(row) + 1) + ' of 3')
}
function updateBlocks() {
  for (const row of blocks.children) {
    row.children[1].disabled = !row.previousElementSibling
    row.children[2].disabled = !row.nextElementSibling
  }
}
blocks.onclick = e => {
  const b = e.target.closest('[data-shift]')
  if (b) moveBlock(b.parentElement, b.dataset.shift === '1' ? b.parentElement.nextElementSibling : b.parentElement.previousElementSibling)
}
bindDrag(blocks, 'li', 'li', moveBlock)
updateBlocks()
$('#copy-call').onclick = e => busy(e.currentTarget, async () => {
  await navigator.clipboard.writeText('POST /mcp\ncreate_proposal\n200 OK')
  toast('Tool call copied')
})

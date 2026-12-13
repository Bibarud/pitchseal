const view = $('#view')
async function studio() {
  try {
    const s = await api('/api/settings')
    let logo = s.logo_data_url,
      reading = false
    const f = (k, t = 'text') => field(k, s[k], t)
    view.innerHTML = `<form class="stack" id="studio"><section class="panel stack"><h2>Agency identity</h2><div class="split">${f('agency_name')}${f('agency_tagline')}</div><div id="drop" class="drop" role="button" tabindex="0"></div><input type="file" hidden id="file" accept="image/png,image/jpeg,image/webp"><div class="actions" id="logo-actions"></div>${choice('accent_theme', ['emerald', 'indigo', 'amber', 'rose', 'slate', 'custom'], s.accent_theme)}${f('custom_accent_hex')}${f('custom_domain')}</section><section class="panel stack"><h2>Billing and kickoff</h2>${dropdown('default_currency', [...new Set([s.default_currency, 'USD', 'EUR', 'GBP', 'INR', 'AUD', 'CAD'])], s.default_currency)}${choice('payment_provider', [...new Set([s.payment_provider, 'stripe', 'paypal', 'razorpay', 'bank'])], s.payment_provider)}${f('payment_link', 'url')}${f('bank_details', 'area')}${f('booking_url', 'url')}</section><button class="primary" id="save-studio">Save workspace settings</button></form>`
    const drop = $('#drop'),
      input = $('#file')
    function preview() {
      drop.innerHTML = logo
        ? `<img width="240" height="120" alt="Replace agency logo" src="${esc(logo)}">`
        : `${icon('upload')}<div>Drop your logo here or choose an image</div><small>PNG, JPEG or WebP, up to 5 MB</small>`
      $('#logo-actions').innerHTML = logo
        ? action('Preview logo', 'expand_content', 'data-enlarge') +
          action('Remove logo', 'delete', 'data-remove')
        : ''
    }
    async function upload(file) {
      if (!file || reading) return
      if (
        !['image/png', 'image/jpeg', 'image/webp'].includes(file.type) ||
        file.size > 5242880
      ) {
        toast('Choose a PNG, JPEG or WebP image under 5 MB')
        return
      }
      reading = true
      $('#save-studio').disabled = true
      drop.innerHTML = spin
      try {
        const reader = new FileReader()
        const result = await new Promise((resolve, reject) => {
          reader.onload = () => resolve(reader.result)
          reader.onerror = () => reject(Error('Could not read image'))
          reader.readAsDataURL(file)
        })
        const im = new Image()
        im.src = result
        await im.decode()
        const scale = Math.min(1, 1200 / Math.max(im.width, im.height))
        const canvas = document.createElement('canvas')
        canvas.width = Math.max(1, Math.round(im.width * scale))
        canvas.height = Math.max(1, Math.round(im.height * scale))
        canvas.getContext('2d').drawImage(im, 0, 0, canvas.width, canvas.height)
        logo =
          result.length < 900000 ? result : canvas.toDataURL('image/webp', 0.83)
        toast('Logo ready to save')
      } catch (e) {
        toast(e.message)
      } finally {
        reading = false
        $('#save-studio').disabled = false
        preview()
      }
    }
    drop.onclick = () => input.click()
    drop.onkeydown = (e) => {
      if (['Enter', ' '].includes(e.key)) {
        e.preventDefault()
        input.click()
      }
    }
    input.onchange = () => upload(input.files[0])
    let depth = 0
    drop.ondragenter = (e) => {
      e.preventDefault()
      depth++
      drop.classList.add('dragging')
    }
    drop.ondragover = (e) => e.preventDefault()
    drop.ondragleave = () => {
      if (--depth === 0) drop.classList.remove('dragging')
    }
    drop.ondrop = (e) => {
      e.preventDefault()
      depth = 0
      drop.classList.remove('dragging')
      upload(e.dataTransfer.files[0])
    }
    document.onpaste = (e) => {
      const file = e.clipboardData.files[0]
      if (file) upload(file)
    }
    $('#logo-actions').onclick = (e) => {
      if (e.target.closest('[data-enlarge]'))
        modal('Agency logo', `<img width="240" height="120" src="${esc(logo)}" alt="Agency logo">`)
      if (e.target.closest('[data-remove]')) {
        logo = ''
        input.value = ''
        preview()
      }
    }
    preview()
    $('#studio').onsubmit = (e) => {
      e.preventDefault()
      const changed = { ...dataForm(e.target), logo_data_url: logo }
      if (
        changed.custom_accent_hex &&
        !/^#[0-9a-f]{6}$/i.test(changed.custom_accent_hex)
      ) {
        toast('Enter a six-digit hex color')
        return
      }
      busy(e.submitter, async () => {
        const latest = await api('/api/settings')
        await api('/api/settings', 'PUT', { ...latest, ...changed })
        toast('Workspace settings saved')
      })
    }
  } catch (e) {
    fail(view, e, studio)
  }
}
studio()

const view = $('#view')
async function developers() {
  try {
    const s = await api('/api/settings'),
      url = location.origin + '/mcp'
    view.innerHTML = `<div class="split"><section class="panel stack"><h2>Connect an MCP client</h2>${choice('client', ['Claude Code', 'Codex', 'Cursor'], 'Claude Code', 'Configuration')}<pre id="config"></pre><button id="copy">${icon('content_copy')} Copy configuration</button></section><section class="panel stack"><h2>Outbound webhook</h2><form class="stack" id="webhook">${field('webhook_url', s.webhook_url, 'url', 'Destination URL')}${field('webhook_secret', s.webhook_secret, 'password', 'Signing secret')}<button>Save webhook</button></form><button id="test-hook">Send test webhook</button><output id="hook-result"></output></section></div><section class="panel stack"><h2>MCP tool tester</h2><form id="rpc" class="stack">${choice('method', ['initialize', 'tools/list', 'tools/call'], 'tools/list', 'JSON-RPC method')}${field('params', '{}', 'area', 'Parameters (JSON)')}<button class="primary">Run request</button></form><pre id="response" aria-live="polite">Ready</pre></section><section class="panel"><h2>REST API reference</h2><div class="row"><label>Workspace API key<input type="password" readonly value="${esc(s.api_key)}"></label><button type="button" id="copy-key">Copy API key</button></div>${table(
      ['Resource', 'Method', 'Path'],
      [
        ['Workspace', 'GET', '/api/dashboard'],
        ['Proposals', 'GET, POST', '/api/proposals'],
        ['Proposal', 'GET, PUT, DELETE', '/api/proposals/{id}'],
        ['Buyer analytics', 'GET', '/api/proposals/{id}/analytics'],
        ['Public proposal', 'GET', '/api/public/proposals/{slug}'],
        [
          'Library',
          'GET, POST',
          '/api/templates, /api/catalog, /api/snippets, /api/clients'
        ],
        ['Workspace settings', 'GET, PUT', '/api/settings'],
        ['Webhook test', 'POST', '/api/webhooks/test'],
        ['Workspace analytics', 'GET', '/api/analytics/overview'],
        ['Proposal status', 'PATCH', '/api/proposals/{id}/status'],
        ['Duplicate draft', 'POST', '/api/proposals/{id}/duplicate'],
        ['Agency reply', 'POST', '/api/proposals/{id}/comments'],
        ['Template to draft', 'POST', '/api/templates/{id}/use'],
        ['Delete template', 'DELETE', '/api/templates/{id}'],
        ...['clients', 'snippets', 'catalog'].map((resource) => [
          pretty(resource),
          'PUT, DELETE',
          '/api/' + resource + '/{id}'
        ]),
        ...['unlock', 'track', 'pricing', 'comments', 'sign', 'onboarding'].map(
          (action) => [
            pretty(action),
            'POST',
            '/api/public/proposals/{slug}/' + action
          ]
        ),
        ['MCP JSON-RPC', 'POST', '/mcp']
      ]
    )}<button id="inspect">Read live dashboard response</button><pre id="rest" hidden></pre></section>`
    function config() {
      const c = $('input[name=client]:checked').value
      $('#config').textContent =
        c === 'Codex'
          ? `[mcp_servers.pitchseal]\nurl = "${url}"`
          : JSON.stringify(
              {
                mcpServers: {
                  pitchseal: c === 'Cursor' ? { url } : { type: 'http', url }
                }
              },
              null,
              2
            )
    }
    $$('[name=client]').forEach((x) => (x.onchange = config))
    config()
    $('#copy').onclick = (e) =>
      busy(e.currentTarget, async () => {
        await navigator.clipboard.writeText($('#config').textContent)
        toast('Configuration copied')
      })
    $('#webhook').onsubmit = (e) => {
      e.preventDefault()
      const form = dataForm(e.target)
      busy(e.submitter, async () => {
        const latest = await api('/api/settings')
        await api('/api/settings', 'PUT', { ...latest, ...form })
        toast('Webhook saved')
      })
    }
    $('#test-hook').onclick = (e) =>
      busy(e.currentTarget, async () => {
        $('#hook-result').textContent = JSON.stringify(
          await api('/api/webhooks/test', 'POST', {}),
          null,
          2
        )
      })
    $$('[name=method]').forEach(
      (b) =>
        (b.onchange = () => {
          $('[name=params]').value =
            b.value === 'tools/call'
              ? JSON.stringify(
                  { name: 'list_proposals', arguments: {} },
                  null,
                  2
                )
              : '{}'
        })
    )
    $('#rpc').onsubmit = (e) => {
      e.preventDefault()
      const f = dataForm(e.target)
      busy(e.submitter, async () => {
        const params = JSON.parse(f.params)
        $('#response').textContent = JSON.stringify(
          await api('/mcp', 'POST', {
            jsonrpc: '2.0',
            id: 1,
            method: f.method,
            params
          }),
          null,
          2
        )
      })
    }
    $('#copy-key').onclick = (e) =>
      busy(e.currentTarget, async () => {
        await navigator.clipboard.writeText(s.api_key)
        toast('Workspace API key copied')
      })
    $('#inspect').onclick = (e) =>
      busy(e.currentTarget, async () => {
        const out = $('#rest')
        out.textContent = JSON.stringify(await api('/api/dashboard'), null, 2)
        out.hidden = false
      })
  } catch (e) {
    fail(view, e, developers)
  }
}
developers()

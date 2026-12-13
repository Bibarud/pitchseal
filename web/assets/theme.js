document.documentElement.dataset.surface =
  localStorage.getItem('ps-surface') ||
  (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')

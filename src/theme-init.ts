try {
  if (window.matchMedia('(prefers-color-scheme: dark)').matches) {
    document.documentElement.dataset.theme = 'dark';
  }
} catch {
  // matchMedia 不可用时仍由 CSS 跟随系统主题。
}

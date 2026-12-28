try {
  const theme = localStorage.getItem('rpgmaker-workshop:theme');
  if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme;
} catch {
  // Storage can be unavailable in restricted WebViews; CSS still follows the system theme.
}

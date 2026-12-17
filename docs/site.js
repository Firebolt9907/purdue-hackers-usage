const status = document.getElementById('copy-status');

for (const button of document.querySelectorAll('button.copy')) {
  const source = document.getElementById(button.dataset.copy);
  const label = button.textContent;
  let timer;
  button.addEventListener('click', async () => {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(source.textContent);
      button.textContent = 'Copied';
      status.textContent = 'Install command copied.';
    } catch {
      const range = document.createRange();
      range.selectNodeContents(source);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      button.textContent = 'Copy selected text';
      status.textContent = 'Automatic copy failed. Copy the selected command manually.';
    }
    timer = setTimeout(() => {
      button.textContent = label;
      status.textContent = '';
    }, 2500);
  });
}

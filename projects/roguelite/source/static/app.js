// Progressive enhancement only: all recommendations and mutations are handled by Rust.
document.querySelectorAll('#filters select').forEach((select) => {
  select.addEventListener('change', () => select.form.requestSubmit());
});

document.querySelectorAll('form[action^="/dismiss/"]').forEach((form) => {
  form.addEventListener('submit', (event) => {
    const button = form.querySelector('button');
    if (button && button.textContent.startsWith('Not for me') && !window.confirm('Dismiss this game from future recommendations?')) {
      event.preventDefault();
    }
  });
});

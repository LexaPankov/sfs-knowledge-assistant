const form = document.querySelector('#question-form');
const question = document.querySelector('#question');
const submit = document.querySelector('#submit');
const result = document.querySelector('#result');
let mode = 'ask';

document.querySelectorAll('.mode').forEach(button => button.addEventListener('click', () => {
  mode = button.dataset.mode;
  document.querySelectorAll('.mode').forEach(item => {
    const active = item === button;
    item.classList.toggle('active', active);
    item.setAttribute('aria-selected', String(active));
  });
  document.querySelector('#question-label').textContent = mode === 'compare' ? 'Which products should I compare?' : 'What would you like to know?';
  question.placeholder = mode === 'compare' ? 'For example: Compare product A and product B for this application.' : 'For example: Which fastener is suitable for this application?';
  submit.querySelector('span:first-child').textContent = mode === 'compare' ? 'Compare products' : 'Get answer';
}));

document.querySelectorAll('.suggestions button').forEach(button => button.addEventListener('click', () => {
  document.querySelector(button.dataset.mode === 'compare' ? '#compare-mode' : '#ask-mode').click();
  question.value = button.dataset.q || button.textContent;
  question.focus();
}));

form.addEventListener('submit', async event => {
  event.preventDefault();
  const text = question.value.trim();
  if (!text) return;
  result.hidden = false;
  document.querySelector('#result-title').textContent = mode === 'compare' ? 'Product comparison' : 'Answer';
  document.querySelector('#result-meta').textContent = '';
  document.querySelector('#status-pill').className = 'status-pill';
  document.querySelector('#status-pill').textContent = 'Searching documents';
  document.querySelector('#answer').innerHTML = '<span class="loading"><span class="spinner"></span>Finding relevant sources and preparing an answer…</span>';
  document.querySelector('#sources-wrap').hidden = true;
  submit.disabled = true;
  submit.querySelector('span:first-child').textContent = 'Working…';
  result.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
  try {
    const response = await fetch(`/api/v1/${mode}`, {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ question: text, language: document.querySelector('#language').value, mode })
    });
    const data = await response.json();
    if (!response.ok) throw new Error(data.error || `Request failed (${response.status})`);
    render(data);
  } catch (error) {
    document.querySelector('#status-pill').className = 'status-pill warning';
    document.querySelector('#status-pill').textContent = 'Could not complete request';
    document.querySelector('#answer').textContent = error.message;
  } finally {
    submit.disabled = false;
    submit.querySelector('span:first-child').textContent = mode === 'compare' ? 'Compare products' : 'Get answer';
  }
});

function render(data) {
  const labels = {
    answered: ['Answer grounded in sources', ''],
    needs_clarification: ['More detail needed', 'neutral'],
    not_in_documents: ['No supporting information found', 'warning'],
    out_of_scope: ['Outside product documentation', 'neutral'],
    needs_human_review: ['Needs specialist review', 'warning']
  };
  const [label, tone] = labels[data.status] || ['Response', 'neutral'];
  const pill = document.querySelector('#status-pill');
  pill.className = `status-pill ${tone}`;
  pill.textContent = label;
  renderAnswer(document.querySelector('#answer'), data.answer || '');
  const meta = [`${data.latency_ms ?? 0} ms`, data.cached ? 'cached' : '', data.verifier_used ? 'checked' : ''].filter(Boolean).join(' · ');
  document.querySelector('#result-meta').textContent = meta;
  const sources = Array.isArray(data.citations) ? data.citations : [];
  document.querySelector('#source-count').textContent = sources.length ? `${sources.length} referenced` : '';
  const container = document.querySelector('#sources');
  container.replaceChildren(...sources.map(source => {
    const card = document.createElement('article');
    card.className = 'source';
    if (source.id) card.id = `source-${source.id}`;
    const title = document.createElement('div');
    title.className = 'source-title';
    if (source.id) {
      const badge = document.createElement('span');
      badge.className = 'source-id';
      badge.textContent = source.id;
      title.append(badge);
    }
    title.append(source.title || source.source || 'Document');
    const location = document.createElement('div');
    location.className = 'source-loc';
    location.textContent = [source.source, source.location].filter(Boolean).join(' · ');
    const excerpt = document.createElement('div');
    excerpt.className = 'source-excerpt';
    excerpt.textContent = source.excerpt || '';
    card.append(title, location, excerpt);
    return card;
  }));
  document.querySelector('#sources-wrap').hidden = sources.length === 0;
}

// Turns inline [S1] markers into links to the matching source card. Model text
// is only ever inserted as text nodes.
function renderAnswer(target, text) {
  const parts = text.split(/(\[S\d+\])/);
  target.replaceChildren(...parts.map(part => {
    const match = part.match(/^\[(S\d+)\]$/);
    if (!match) return document.createTextNode(part);
    const link = document.createElement('a');
    link.className = 'cite';
    link.href = `#source-${match[1]}`;
    link.textContent = match[1];
    link.addEventListener('click', event => {
      const card = document.getElementById(`source-${match[1]}`);
      if (!card) return;
      event.preventDefault();
      card.scrollIntoView({ behavior: 'smooth', block: 'center' });
      card.classList.remove('flash');
      void card.offsetWidth;
      card.classList.add('flash');
    });
    return link;
  }));
}

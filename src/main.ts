import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import MiniWidget from './components/MiniWidget.svelte';

const target = document.getElementById('app');
if (!target) {
  throw new Error('Root #app element missing');
}

const isWidgetView =
  typeof window !== 'undefined' &&
  new URLSearchParams(window.location.search).get('view') === 'widget';

if (isWidgetView) {
  mount(MiniWidget, { target });
} else {
  mount(App, { target });
}

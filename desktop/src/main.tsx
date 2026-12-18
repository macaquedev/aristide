import React from 'react';
import ReactDOM from 'react-dom/client';
import { MantineProvider, createTheme } from '@mantine/core';
import '@mantine/core/styles.css';
import '@fontsource/ibm-plex-sans/latin-400.css';
import '@fontsource/ibm-plex-sans/latin-600.css';
import '@fontsource/ibm-plex-sans/latin-ext-400.css';
import '@fontsource/ibm-plex-sans/latin-ext-600.css';
import './style.css';
import { App } from './App';
const Study = React.lazy(() => import('./design/Study').then(module => ({ default: module.Study })));

const theme = createTheme({
  fontFamily: 'IBM Plex Sans, sans-serif',
  fontSizes: { xs: '0.8rem', sm: '1rem', md: '1rem', lg: '1.25rem', xl: '1.25rem' },
  headings: { fontFamily: 'IBM Plex Sans, sans-serif', fontWeight: '600' },
  colors: { jade: ['#e4faf4', '#bbf4e4', '#92ecd4', '#73e1c4', '#51ceaf', '#36bb9b', '#1a987b', '#107a63', '#08624f', '#034438'] },
  primaryColor: 'jade',
  primaryShade: { dark: 3, light: 7 },
  autoContrast: true,
  luminanceThreshold: 0.45,
  defaultRadius: 'xs',
});

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode><MantineProvider theme={theme} defaultColorScheme="dark"><React.Suspense fallback={null}>{new URLSearchParams(location.search).has('study') ? <Study/> : <App />}</React.Suspense></MantineProvider></React.StrictMode>,
);

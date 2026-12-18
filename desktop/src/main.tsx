import React from 'react';
import ReactDOM from 'react-dom/client';
import { MantineProvider, createTheme } from '@mantine/core';
import '@mantine/core/styles.css';
import '@fontsource/source-serif-4/latin-400.css';
import '@fontsource/source-serif-4/latin-600.css';
import '@fontsource/source-serif-4/latin-ext-400.css';
import '@fontsource/source-serif-4/latin-ext-600.css';
import '@fontsource/source-serif-4/latin-400-italic.css';
import '@fontsource/source-serif-4/latin-ext-400-italic.css';
import './style.css';
import { App } from './App';
const Study = React.lazy(() => import('./design/Study').then(module => ({ default: module.Study })));

const theme = createTheme({
  fontFamily: 'Source Serif 4, Georgia, serif',
  fontSizes: { xs: '0.8rem', sm: '1rem', md: '1rem', lg: '1.25rem', xl: '1.25rem' },
  headings: { fontFamily: 'Source Serif 4, Georgia, serif', fontWeight: '600' },
  colors: {
    dark: ['#f1ede0', '#d9d5ca', '#b4b0a4', '#8e8b81', '#5b5a52', '#42413a', '#2b2b27', '#1b1b19', '#141412', '#10100f'],
    ochre: ['#fff8dd', '#ffefb0', '#ffe484', '#ffcf53', '#f7ba33', '#edab21', '#c7860b', '#915400', '#714000', '#512900'] },
  primaryColor: 'ochre',
  primaryShade: { dark: 3, light: 7 },
  autoContrast: true,
  luminanceThreshold: 0.45,
  defaultRadius: 'xs',
});

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode><MantineProvider theme={theme} defaultColorScheme="dark"><React.Suspense fallback={null}>{new URLSearchParams(location.search).has('study') ? <Study/> : <App />}</React.Suspense></MantineProvider></React.StrictMode>,
);

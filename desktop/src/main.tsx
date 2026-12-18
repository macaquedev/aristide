import React from 'react';
import ReactDOM from 'react-dom/client';
import { MantineProvider, createTheme } from '@mantine/core';
import '@mantine/core/styles.css';
import '@fontsource-variable/geist';
import './style.css';
import { App } from './App';
const Study = React.lazy(() => import('./design/Study').then(module => ({ default: module.Study })));

const theme = createTheme({
  fontFamily: 'Geist Variable, system-ui, sans-serif',
  fontSizes: { xs: '0.8rem', sm: '1rem', md: '1rem', lg: '1.125rem', xl: '1.125rem' },
  headings: { fontFamily: 'Geist Variable, system-ui, sans-serif', fontWeight: '600' },
  colors: {
    dark: ['#f4f5f8', '#d7d9df', '#a1a5b0', '#868996', '#555862', '#34353d', '#222329', '#101115', '#0d0e11', '#08090b'],
    iris: ['#edf1ff', '#d9e2ff', '#bdcdff', '#9ab5ff', '#7799ff', '#547cff', '#3b63ee', '#2d4fd1', '#203da5', '#172c78'],
  },
  primaryColor: 'iris',
  primaryShade: { dark: 3, light: 7 },
  autoContrast: true,
  luminanceThreshold: 0.45,
  defaultRadius: 'md',
});

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode><MantineProvider theme={theme} defaultColorScheme="dark"><React.Suspense fallback={null}>{new URLSearchParams(location.search).has('study') ? <Study/> : <App />}</React.Suspense></MantineProvider></React.StrictMode>,
);

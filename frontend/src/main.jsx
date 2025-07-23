import React from 'react'
import { createRoot } from 'react-dom/client'
import './tailwind.css'
import App from './App'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import '../src/locals/i18n.js';

const queryClient = new QueryClient();

createRoot(document.getElementById('root')).render(
    <React.StrictMode>
        <QueryClientProvider client={queryClient}>
            <App />
        </QueryClientProvider>
    </React.StrictMode>
);

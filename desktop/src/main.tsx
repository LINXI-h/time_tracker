import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import { installSpringEasing } from './lib/motion';
import './styles/tokens.css';
import './styles/base.css';
import './styles/components.css';
import './styles/pages.css';

// 启动时把弹簧 ODE 采样成 CSS linear() 缓动并写入 --ease-spring
installSpringEasing();
document.documentElement.dataset.env = window.tt ? 'electron' : 'browser';

const container = document.getElementById('root');
if (!container) throw new Error('#root not found');
createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
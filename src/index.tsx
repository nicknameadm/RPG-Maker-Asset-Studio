import { render } from '@solidjs/web';
import App from './App';
import { applyStoredTheme } from './hooks/useTheme';
import './styles/index.css';

applyStoredTheme();

render(() => <App />, document.getElementById('root')!);

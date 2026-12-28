import type { ThemePreference } from '../hooks/useTheme';
import { Icon } from '../icons';

interface AppHeaderProps {
  title: string;
  subtitle: string;
  themePreference: ThemePreference;
  themeLabel: string;
  themeButton: string;
  themeHint: string;
  onCycleTheme: () => void;
  langButton: string;
  langSwitch: string;
  onToggleLanguage: () => void;
}

function themeIcon(preference: ThemePreference) {
  if (preference === 'system') return 'monitor' as const;
  return preference === 'dark' ? ('moon' as const) : ('sun' as const);
}

export function AppHeader(props: AppHeaderProps) {
  return (
    <header class="app-header">
      <div class="brand">
        <span class="brand-mark" aria-hidden="true">
          <Icon name="gem" size={20} />
        </span>
        <div class="brand-copy">
          <h1>{props.title}</h1>
          <p class="subtitle">{props.subtitle}</p>
        </div>
      </div>
      <div class="header-actions">
        <button
          type="button"
          class="language-button"
          onClick={() => props.onCycleTheme()}
          aria-label={`${props.themeButton}: ${props.themeLabel}`}
          title={`${props.themeButton} · ${props.themeHint}`}
        >
          <Icon name={themeIcon(props.themePreference)} size={15} />
          <span>{props.themeLabel}</span>
        </button>
        <button
          type="button"
          class="language-button"
          onClick={() => props.onToggleLanguage()}
          aria-label={props.langSwitch}
          title={props.langSwitch}
        >
          <Icon name="globe" size={15} />
          <span>{props.langButton}</span>
        </button>
      </div>
    </header>
  );
}

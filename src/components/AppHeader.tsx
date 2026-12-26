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

export function AppHeader({
  title,
  subtitle,
  themePreference,
  themeLabel,
  themeButton,
  themeHint,
  onCycleTheme,
  langButton,
  langSwitch,
  onToggleLanguage,
}: AppHeaderProps) {
  return (
    <header className="app-header">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true"><Icon name="gem" size={20} /></span>
        <div className="brand-copy">
          <h1>{title}</h1>
          <p className="subtitle">{subtitle}</p>
        </div>
      </div>
      <div className="header-actions">
        <button
          type="button"
          className="language-button"
          onClick={onCycleTheme}
          aria-label={`${themeButton}: ${themeLabel}`}
          title={`${themeButton} · ${themeHint}`}
        >
          <Icon name={themePreference === 'system' ? 'monitor' : themePreference === 'dark' ? 'moon' : 'sun'} size={15} />
          <span>{themeLabel}</span>
        </button>
        <button
          type="button"
          className="language-button"
          onClick={onToggleLanguage}
          aria-label={langSwitch}
          title={langSwitch}
        >
          <Icon name="globe" size={15} />
          <span>{langButton}</span>
        </button>
      </div>
    </header>
  );
}

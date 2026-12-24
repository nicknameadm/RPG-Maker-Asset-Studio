import { Icon } from '../icons';

interface AppHeaderProps {
  title: string;
  subtitle: string;
  langButton: string;
  langSwitch: string;
  onToggleLanguage: () => void;
}

export function AppHeader({ title, subtitle, langButton, langSwitch, onToggleLanguage }: AppHeaderProps) {
  return (
    <header className="app-header">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true"><Icon name="gem" size={20} /></span>
        <div className="brand-copy">
          <h1>{title}</h1>
          <p className="subtitle">{subtitle}</p>
        </div>
      </div>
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
    </header>
  );
}

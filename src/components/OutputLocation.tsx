import type { Copy } from '../i18n';

interface OutputLocationProps {
  t: Copy;
  path: string;
  onPick: () => void;
}

export function OutputLocation({ t, path, onPick }: OutputLocationProps) {
  return (
    <div className="field-group">
      <span className="field-label">{t.outputLocation}</span>
      <button type="button" className="secondary-button output-location" onClick={onPick}>
        {path || t.chooseOutputLocation}
      </button>
      <p className="field-hint">{t.outputLocationHint}</p>
    </div>
  );
}

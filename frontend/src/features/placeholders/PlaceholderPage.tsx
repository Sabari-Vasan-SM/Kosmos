import React from 'react';

interface PlaceholderPageProps {
  title: string;
  phase: string;
  description: string;
  highlights: string[];
}

export const PlaceholderPage: React.FC<PlaceholderPageProps> = ({
  title,
  phase,
  description,
  highlights,
}) => {
  return (
    <div>
      <div className="page-header">
        <div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <h2 className="page-title">{title}</h2>
            <span className="badge badge-primary">{phase}</span>
          </div>
          <p className="page-subtitle">{description}</p>
        </div>
      </div>

      <div className="card" style={{ maxWidth: 640 }}>
        <h3 className="card-title" style={{ marginBottom: 12 }}>
          Planned Capabilities
        </h3>
        <ul
          style={{
            margin: 0,
            paddingLeft: 18,
            color: 'var(--md-sys-color-on-surface-variant)',
            display: 'flex',
            flexDirection: 'column',
            gap: 8,
          }}
        >
          {highlights.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </div>
    </div>
  );
};

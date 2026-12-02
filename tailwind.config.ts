import type { Config } from 'tailwindcss'

export default {
  darkMode: ['class', '[data-theme="dark"]'],
  content: ['./index.html', './src/**/*.{vue,ts,tsx}'],
  theme: {
    extend: {
      colors: {
        bg: {
          base: 'var(--bg-base)',
          surface: 'var(--bg-surface)',
          elevated: 'var(--bg-elevated)',
          inset: 'var(--bg-inset)',
        },
        line: {
          subtle: 'var(--border-subtle)',
          DEFAULT: 'var(--border-default)',
          strong: 'var(--border-strong)',
        },
        ink: {
          DEFAULT: 'var(--text-primary)',
          second: 'var(--text-secondary)',
          third: 'var(--text-tertiary)',
          disabled: 'var(--text-disabled)',
        },
        accent: {
          DEFAULT: 'var(--accent)',
          weak: 'var(--accent-weak)',
          border: 'var(--accent-border)',
          ink: 'var(--accent-ink)',
        },
        success: { DEFAULT: 'var(--success)', weak: 'var(--success-weak)', border: 'var(--success-border)' },
        warning: { DEFAULT: 'var(--warning)', weak: 'var(--warning-weak)', border: 'var(--warning-border)' },
        danger: { DEFAULT: 'var(--danger)', weak: 'var(--danger-weak)', border: 'var(--danger-border)' },
        info: { DEFAULT: 'var(--info)', weak: 'var(--info-weak)', border: 'var(--info-border)' },
      },
      fontFamily: {
        ui: ['var(--font-ui)'],
        mono: ['var(--font-mono)'],
      },
      borderRadius: { xs: '3px', sm: '5px', md: '7px', lg: '10px', xl: '14px' },
    },
  },
  plugins: [],
} satisfies Config

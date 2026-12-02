import { cva, type VariantProps } from 'class-variance-authority'

export { default as Badge } from './Badge.vue'

export const badgeVariants = cva(
  'inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs font-medium transition-colors whitespace-nowrap',
  {
    variants: {
      variant: {
        default: 'border-transparent bg-primary text-primary-foreground',
        secondary: 'border-transparent bg-secondary text-secondary-foreground',
        destructive: 'border-transparent bg-destructive/15 text-destructive border-destructive/30',
        success: 'border-transparent bg-success/15 text-success border-success/30',
        warning: 'border-transparent bg-warning/15 text-warning border-warning/30',
        info: 'border-transparent bg-info/15 text-info border-info/30',
        accent: 'border-transparent bg-accent/15 text-accent border-accent/30',
        outline: 'text-foreground',
      },
      dot: { true: 'before:mr-1 before:inline-block before:h-1.5 before:w-1.5 before:rounded-full before:bg-current', false: '' },
    },
    defaultVariants: { variant: 'default', dot: false },
  },
)

export type BadgeVariants = VariantProps<typeof badgeVariants>

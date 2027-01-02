/**
 * Whether a job's, sweep's or prepare run's `status` says it was canceled: `canceled`, or `cancelled`, its spelling
 * from a CLI before 0.16, until 0.17.0 (deprecations: runner-cancelled-status).
 */
export const isCanceled = (status: string | undefined): boolean => status === 'canceled' || status === 'cancelled'

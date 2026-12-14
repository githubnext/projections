import { SetMetadata } from '@nestjs/common';

/** The shop's convention: a worker names the queue it consumes. */
export const QUEUE = 'shop:queue';
export const Consumes = (queue: string) => SetMetadata(QUEUE, queue);

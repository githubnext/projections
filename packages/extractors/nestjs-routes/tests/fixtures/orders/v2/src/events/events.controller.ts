import { Controller, MessageEvent, Sse } from '@nestjs/common';
import { Observable, interval, map } from 'rxjs';

@Controller('events')
export class EventsController {
  @Sse('orders')
  orders(): Observable<MessageEvent> {
    return interval(1000).pipe(map(() => ({ data: { type: 'heartbeat' } })));
  }
}

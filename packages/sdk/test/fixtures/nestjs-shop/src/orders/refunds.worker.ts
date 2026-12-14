import { Injectable } from '@nestjs/common';
import { Consumes } from '../queues';
import { OrdersService } from './orders.service';

@Consumes('refunds')
@Injectable()
export class RefundsWorker {
  constructor(private readonly orders: OrdersService) {}
  handle(order: string): string { return this.orders.place(order); }
}

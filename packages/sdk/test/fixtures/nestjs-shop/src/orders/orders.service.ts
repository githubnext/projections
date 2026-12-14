import { Injectable } from '@nestjs/common';

@Injectable()
export class OrdersService {
  place(order: string): string { return order; }
}

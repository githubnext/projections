import { Injectable } from '@nestjs/common';

export interface Order {
  id: string;
  customerId: string;
  status: 'open' | 'cancelled' | 'shipped';
}

@Injectable()
export class OrdersService {
  private readonly orders = new Map<string, Order>();

  list(): Order[] {
    return [...this.orders.values()];
  }

  find(id: string): Order | undefined {
    return this.orders.get(id);
  }
}

import { Controller, Get, Param, Version } from '@nestjs/common';
import { CustomersService } from './customers.service';

@Controller({ path: 'customers', version: '1' })
export class CustomersController {
  constructor(private readonly customers: CustomersService) {}

  @Get(['', 'list'])
  findAll(): string[] {
    return [];
  }

  @Get(':customerId/orders')
  @Version(['1', '2'])
  orders(@Param('customerId') customerId: string): string[] {
    return this.customers.ordersOf(customerId).map(order => order.id);
  }
}

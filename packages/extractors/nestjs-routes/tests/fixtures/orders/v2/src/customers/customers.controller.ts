import { Controller, Get, Param, Version } from '@nestjs/common';

@Controller({ path: 'customers', version: '1' })
export class CustomersController {
  @Get(['', 'list'])
  findAll(): string[] {
    return [];
  }

  @Get(':customerId/orders')
  @Version(['1', '2'])
  orders(@Param('customerId') customerId: string): string[] {
    return [customerId];
  }
}

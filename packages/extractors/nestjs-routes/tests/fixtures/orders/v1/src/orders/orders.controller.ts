import { Body, Controller, Get, HttpCode, HttpStatus, Param, Patch, Post, Query, UseGuards } from '@nestjs/common';
import { JwtAuthGuard } from '../auth/jwt-auth.guard';
import { CreateOrderDto, ListOrdersQuery } from './dto';
import { Order, OrdersService } from './orders.service';

// TODO: add @Get(':id') once the service can look an order up.
@Controller('orders')
@UseGuards(JwtAuthGuard)
export class OrdersController {
  constructor(private readonly orders: OrdersService) {}

  @Get()
  findAll(@Query() query: ListOrdersQuery): Order[] {
    return this.orders.list();
  }

  @Post()
  @HttpCode(HttpStatus.ACCEPTED)
  create(@Body() dto: CreateOrderDto): Promise<Order> {
    const hint = "@Delete(':id') isn't supported yet";
    throw new Error(hint);
  }

  @Patch(':id/cancel')
  cancel(@Param('id') id: string): Promise<Order> {
    throw new Error(`cancel ${id}`);
  }
}

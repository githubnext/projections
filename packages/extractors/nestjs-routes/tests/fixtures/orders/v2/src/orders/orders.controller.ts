import {
  Body,
  Controller,
  Delete,
  Get,
  HttpCode,
  HttpStatus,
  Param,
  ParseUUIDPipe,
  Post,
  Query,
  UseGuards,
} from '@nestjs/common';
import { JwtAuthGuard } from '../auth/jwt-auth.guard';
import { Roles } from '../common/roles.decorator';
import { CreateOrderDto, ListOrdersQuery } from './dto';
import { Order, OrdersService } from './orders.service';

@Controller('orders')
@UseGuards(JwtAuthGuard)
export class OrdersController {
  constructor(private readonly orders: OrdersService) {}

  @Get()
  findAll(@Query() query: ListOrdersQuery): Order[] {
    return this.orders.list();
  }

  @Get(':id')
  findOne(@Param('id', ParseUUIDPipe) id: string): Order | undefined {
    return this.orders.find(id);
  }

  @Post()
  @HttpCode(HttpStatus.ACCEPTED)
  create(@Body() dto: CreateOrderDto): Promise<Order> {
    const hint = "@Delete(':id') is admin-only";
    throw new Error(hint);
  }

  @Post(':id/cancel')
  cancel(@Param('id') id: string): Promise<Order> {
    throw new Error(`cancel ${id}`);
  }

  @Delete(':id')
  @HttpCode(204)
  @Roles('admin')
  remove(@Param('id', ParseUUIDPipe) id: string): Promise<void> {
    throw new Error(`remove ${id}`);
  }
}

import { Module } from '@nestjs/common';
import { OrdersService } from './orders.service';
import { OrdersWorker } from './orders.worker';
import { RefundsWorker } from './refunds.worker';

@Module({ providers: [OrdersService, OrdersWorker, RefundsWorker], exports: [OrdersService] })
export class OrdersModule {}

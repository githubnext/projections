import { Module } from '@nestjs/common';
import { OrdersService } from './orders.service';
import { OrdersWorker } from './orders.worker';
import { RefundsWorker } from './refunds.worker';

// A value provider has no class, so no queue: the convention skips it.
@Module({
  providers: [OrdersService, OrdersWorker, RefundsWorker, { provide: 'SHOP_NAME', useValue: 'shop' }],
  exports: [OrdersService],
})
export class OrdersModule {}

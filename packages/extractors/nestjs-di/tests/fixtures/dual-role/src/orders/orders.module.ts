import { Module } from '@nestjs/common';
import { PaymentsModule } from '../payments/payments.module';
import { AuditLogger } from './audit.logger';
import { OrdersController } from './orders.controller';
import { OrdersRepository } from './orders.repository';
import { OrdersService } from './orders.service';
import { RequestContext } from './request-context';
import { CLOCK, type Clock } from './tokens';

export function systemClock(): Clock {
  return { now: () => new Date() };
}

// The controller is a provider too: two registrations of one class in one module, which the controller's role names.
@Module({
  imports: [PaymentsModule],
  controllers: [OrdersController],
  providers: [
    OrdersService,
    OrdersRepository,
    RequestContext,
    AuditLogger,
    OrdersController,
    { provide: CLOCK, useFactory: systemClock },
  ],
})
export class OrdersModule {}

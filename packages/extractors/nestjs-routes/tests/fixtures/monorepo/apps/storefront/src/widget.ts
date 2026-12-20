import { Get, Injectable } from '@nestjs/common';
import { Controller, Get as RcGet } from 'routing-controllers';

// Decorated, but not a controller: its methods aren't routes.
@Injectable()
export class WidgetService {
  @Get('widgets')
  list(): void {}
}

// A controller of another framework that also names its decorator Controller.
@Controller('/rc')
export class OtherFrameworkController {
  @RcGet('/items')
  items(): void {}
}

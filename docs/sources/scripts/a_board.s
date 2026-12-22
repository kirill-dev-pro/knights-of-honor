module a_board;

int main(CArmy *pArmy, long h)
{
  long res = 0;

  if (!pArmy)
    return 0;

  //?!? wtf ?!?
  //if (!h)
  //  h = pArmy->GetHome();

  if (h) {
    if (!pArmy->CanDeploy(h, FALSE))
      return 0;

    while (res < MSR_ARRIVED)
      res = pArmy->MoveTowardsH(this, h, pArmy->FightRange(h), 1000, (long *) 0);

    if (res != MSR_ARRIVED || pArmy->Deploy(h))
      return 0;

    pArmy->SetStatusID(AS_BOARDING);

    //this->Sleep(2000);
  }

  pArmy->Board();

  return 0;
};
